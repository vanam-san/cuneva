//! Encrypted backups (PROJECT_SHEET §5, D5).
//!
//! The backup password is set once. Argon2id turns it, with a random salt, into an X25519
//! secret key; only the matching **public** key is kept on the device (`backups/state.json`).
//! So the app can seal new backups (automatic ones included) without the password, but cannot
//! open any of them: opening needs the password again.
//!
//! Each file is sealed to the public key: a fresh ephemeral X25519 key, HKDF-SHA256 over the
//! shared secret, and XChaCha20-Poly1305 over 64 KiB chunks (the STREAM construction: the nonce
//! holds a random prefix, the chunk counter and a last-chunk flag, so reordered, dropped or cut
//! chunks fail). Every chunk also authenticates the whole header.
//!
//! ```text
//! "CUNEVA-ENCRYPTED\n"                 17 bytes, the magic
//! memory KiB, passes, lanes            3 × u32 little-endian, Argon2id cost
//! salt                                 16 bytes
//! recipient public key                 32 bytes (lets a wrong password be told from damage)
//! ephemeral public key                 32 bytes
//! nonce prefix                         15 bytes
//! chunks                               (≤ 64 KiB + 16-byte tag) each, the last one flagged
//! ```
//!
//! The plaintext is the ordinary `.cunevabak` ZIP, so everything after decryption is shared
//! with unencrypted backups.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use super::not_a_backup;
use crate::access::verifier::{self, Cost};
use crate::error::{AppError, AppResult};

pub const MAGIC: &[u8; 17] = b"CUNEVA-ENCRYPTED\n";
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
const PREFIX: usize = 15;
pub const HEADER_LEN: usize = MAGIC.len() + 12 + 16 + 32 + 32 + PREFIX;
const INFO: &[u8] = b"cuneva backup v1: x25519 hkdf-sha256 xchacha20poly1305";

/// Highest Argon2id cost a file may ask for, so a crafted file cannot stall the app.
const MAX_MEMORY_KIB: u32 = 256 * 1024;
const MAX_PASSES: u32 = 16;
const MAX_LANES: u32 = 4;

/// The backup key kept on the device: the Argon2id cost and salt, and the public key. The
/// password and the secret key are never stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyInfo {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
    pub salt: [u8; 16],
    pub public_key: [u8; 32],
}

fn random<const N: usize>() -> AppResult<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|e| AppError::Invalid(format!("no random source: {e}")))?;
    Ok(bytes)
}

fn secret_from(password: &str, salt: &[u8; 16], cost: Cost) -> AppResult<StaticSecret> {
    let mut bytes = Zeroizing::new([0u8; 32]);
    verifier::derive_key(password, salt, cost, &mut bytes[..])?;
    Ok(StaticSecret::from(*bytes))
}

/// Make the backup key for a new backup password.
pub fn new_key(password: &str, cost: Cost) -> AppResult<KeyInfo> {
    verifier::check_new_password(password)?;
    let salt = random::<16>()?;
    let secret = secret_from(password, &salt, cost)?;
    Ok(KeyInfo {
        memory_kib: cost.memory_kib,
        passes: cost.passes,
        lanes: cost.lanes,
        salt,
        public_key: PublicKey::from(&secret).to_bytes(),
    })
}

fn header(key: &KeyInfo, ephemeral: &[u8; 32], prefix: &[u8; PREFIX]) -> Vec<u8> {
    let mut h = Vec::with_capacity(HEADER_LEN);
    h.extend_from_slice(MAGIC);
    h.extend_from_slice(&key.memory_kib.to_le_bytes());
    h.extend_from_slice(&key.passes.to_le_bytes());
    h.extend_from_slice(&key.lanes.to_le_bytes());
    h.extend_from_slice(&key.salt);
    h.extend_from_slice(&key.public_key);
    h.extend_from_slice(ephemeral);
    h.extend_from_slice(prefix);
    debug_assert_eq!(h.len(), HEADER_LEN);
    h
}

fn cipher(
    shared: &[u8; 32],
    ephemeral: &[u8; 32],
    recipient: &[u8; 32],
) -> AppResult<XChaCha20Poly1305> {
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(ephemeral);
    salt[32..].copy_from_slice(recipient);
    let mut key = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(&salt), shared)
        .expand(INFO, &mut key[..])
        .map_err(|e| AppError::Invalid(format!("key expansion: {e}")))?;
    XChaCha20Poly1305::new_from_slice(&key[..])
        .map_err(|e| AppError::Invalid(format!("cipher key: {e}")))
}

fn nonce(prefix: &[u8; PREFIX], counter: u64, last: bool) -> XNonce {
    let mut n = [0u8; 24];
    n[..PREFIX].copy_from_slice(prefix);
    n[PREFIX..PREFIX + 8].copy_from_slice(&counter.to_be_bytes());
    n[23] = u8::from(last);
    XNonce::from(n)
}

/// Read until `buf` is full or the input ends.
fn read_full(input: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match input.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// Call `f` with each chunk of `size` bytes, its index and whether it is the last one. There is
/// always at least one (possibly empty) chunk, and only the final one is flagged.
fn for_each_chunk(
    input: &mut impl Read,
    size: usize,
    mut f: impl FnMut(&[u8], u64, bool) -> AppResult<()>,
) -> AppResult<()> {
    let mut current = vec![0u8; size];
    let mut next = vec![0u8; size];
    let mut n = read_full(input, &mut current)?;
    let mut counter = 0u64;
    loop {
        if n < size {
            return f(&current[..n], counter, true);
        }
        let m = read_full(input, &mut next)?;
        if m == 0 {
            return f(&current[..n], counter, true);
        }
        f(&current[..n], counter, false)?;
        std::mem::swap(&mut current, &mut next);
        n = m;
        counter += 1;
    }
}

/// Whether a file starts like an encrypted backup.
pub fn is_encrypted(start: &[u8]) -> bool {
    start.starts_with(MAGIC)
}

/// Whether the file at `path` is an encrypted backup.
pub fn file_is_encrypted(path: &Path) -> AppResult<bool> {
    let mut start = [0u8; MAGIC.len()];
    let n = read_full(&mut File::open(path)?, &mut start)?;
    Ok(is_encrypted(&start[..n]))
}

/// Seal `input` (a `.cunevabak` ZIP) to `key` and write the encrypted backup to `out`.
pub fn encrypt(input: &mut impl Read, out: &mut impl Write, key: &KeyInfo) -> AppResult<()> {
    let ephemeral = StaticSecret::from(random::<32>()?);
    let ephemeral_public = PublicKey::from(&ephemeral).to_bytes();
    let shared = ephemeral.diffie_hellman(&PublicKey::from(key.public_key));
    if !shared.was_contributory() {
        return Err(AppError::Invalid(
            "the saved backup key is not valid".into(),
        ));
    }
    let prefix = random::<PREFIX>()?;
    let head = header(key, &ephemeral_public, &prefix);
    let cipher = cipher(shared.as_bytes(), &ephemeral_public, &key.public_key)?;
    out.write_all(&head)?;
    for_each_chunk(input, CHUNK, |chunk, counter, last| {
        let sealed = cipher
            .encrypt(
                &nonce(&prefix, counter, last),
                Payload {
                    msg: chunk,
                    aad: &head,
                },
            )
            .map_err(|_| AppError::Invalid("encryption failed".into()))?;
        out.write_all(&sealed)?;
        Ok(())
    })
}

/// Encrypt the file `from` into a new file `to`.
pub fn encrypt_file(from: &Path, to: &Path, key: &KeyInfo) -> AppResult<()> {
    let mut out = File::create(to)?;
    encrypt(&mut File::open(from)?, &mut out, key)?;
    out.sync_all()?;
    Ok(())
}

fn u32_at(head: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]])
}

/// Open an encrypted backup with its backup password, writing the plaintext ZIP to `out` (at
/// most `limit` bytes). A wrong password is [`AppError::WrongBackupPassword`]; anything changed
/// or cut short is "not a Cuneva backup, or damaged".
pub fn decrypt(
    input: &mut impl Read,
    out: &mut impl Write,
    password: &str,
    limit: u64,
) -> AppResult<()> {
    let mut head = [0u8; HEADER_LEN];
    if read_full(input, &mut head)? != HEADER_LEN || !is_encrypted(&head) {
        return Err(not_a_backup("encrypted header cut short"));
    }
    let mut at = MAGIC.len();
    let cost = Cost {
        memory_kib: u32_at(&head, at),
        passes: u32_at(&head, at + 4),
        lanes: u32_at(&head, at + 8),
    };
    at += 12;
    if cost.memory_kib > MAX_MEMORY_KIB
        || cost.passes == 0
        || cost.passes > MAX_PASSES
        || cost.lanes == 0
        || cost.lanes > MAX_LANES
    {
        return Err(not_a_backup("unsupported encryption settings"));
    }
    let take = |at: &mut usize, n: usize| {
        let s = &head[*at..*at + n];
        *at += n;
        s
    };
    let salt: [u8; 16] = take(&mut at, 16).try_into().expect("16 bytes");
    let recipient: [u8; 32] = take(&mut at, 32).try_into().expect("32 bytes");
    let ephemeral: [u8; 32] = take(&mut at, 32).try_into().expect("32 bytes");
    let prefix: [u8; PREFIX] = take(&mut at, PREFIX).try_into().expect("prefix");

    // A too-long password cannot be the right one (it could never have been set).
    if password.len() > verifier::MAX_PASSWORD_BYTES {
        return Err(AppError::WrongBackupPassword);
    }
    let secret = secret_from(password, &salt, cost).map_err(|e| match e {
        AppError::Invalid(_) => not_a_backup("unsupported encryption settings"),
        other => other,
    })?;
    if PublicKey::from(&secret).to_bytes() != recipient {
        return Err(AppError::WrongBackupPassword);
    }
    let shared = secret.diffie_hellman(&PublicKey::from(ephemeral));
    if !shared.was_contributory() {
        return Err(not_a_backup("invalid encryption key in the header"));
    }
    let cipher = cipher(shared.as_bytes(), &ephemeral, &recipient)?;

    let mut total = 0u64;
    for_each_chunk(input, CHUNK + TAG, |sealed, counter, last| {
        if sealed.len() < TAG {
            return Err(not_a_backup("encrypted data cut short"));
        }
        let plain = Zeroizing::new(
            cipher
                .decrypt(
                    &nonce(&prefix, counter, last),
                    Payload {
                        msg: sealed,
                        aad: &head,
                    },
                )
                .map_err(|_| not_a_backup("the encrypted data was changed or cut short"))?,
        );
        total += plain.len() as u64;
        if total > limit {
            return Err(AppError::Invalid(format!(
                "the file is larger than {} MiB",
                limit >> 20
            )));
        }
        out.write_all(&plain)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::verifier::TEST_COST;

    const PW: &str = "backup password";

    fn sealed(data: &[u8], key: &KeyInfo) -> Vec<u8> {
        let mut out = Vec::new();
        encrypt(&mut &data[..], &mut out, key).unwrap();
        out
    }

    fn open(file: &[u8], password: &str) -> AppResult<Vec<u8>> {
        let mut out = Vec::new();
        decrypt(&mut &file[..], &mut out, password, u64::MAX)?;
        Ok(out)
    }

    #[test]
    fn round_trips_at_every_chunk_boundary() {
        let key = new_key(PW, TEST_COST).unwrap();
        for len in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 3 * CHUNK, 3 * CHUNK + 7] {
            let data: Vec<u8> = (0..len).map(|i| (i * 31 % 251) as u8).collect();
            let file = sealed(&data, &key);
            assert!(is_encrypted(&file));
            assert_eq!(open(&file, PW).unwrap(), data, "length {len}");
        }
    }

    #[test]
    fn only_the_public_key_is_kept() {
        let key = new_key(PW, TEST_COST).unwrap();
        let json = serde_json::to_string(&key).unwrap();
        assert!(!json.contains(PW));
        assert_eq!(
            serde_json::from_str::<KeyInfo>(&json).unwrap(),
            key,
            "the key round-trips through state.json"
        );
        // Each file uses a new ephemeral key and nonce prefix.
        assert_ne!(sealed(b"same", &key), sealed(b"same", &key));
    }

    #[test]
    fn a_wrong_password_is_told_apart_from_damage() {
        let key = new_key(PW, TEST_COST).unwrap();
        let file = sealed(b"records", &key);
        assert!(matches!(
            open(&file, "backup passwore"),
            Err(AppError::WrongBackupPassword)
        ));
        assert!(matches!(
            open(&file, ""),
            Err(AppError::WrongBackupPassword)
        ));
        assert!(matches!(
            open(&file, &"x".repeat(5000)),
            Err(AppError::WrongBackupPassword)
        ));
    }

    #[test]
    fn changes_and_cuts_are_refused() {
        let key = new_key(PW, TEST_COST).unwrap();
        let data = vec![7u8; 2 * CHUNK + 100];
        let file = sealed(&data, &key);
        let damaged = |f: Vec<u8>| matches!(open(&f, PW), Err(AppError::NotABackup(_)));

        let mut flipped = file.clone();
        *flipped.last_mut().unwrap() ^= 1;
        assert!(damaged(flipped), "a changed byte");

        let mut header = file.clone();
        header[HEADER_LEN - 1] ^= 1; // the nonce prefix
        assert!(damaged(header), "a changed header");

        assert!(damaged(file[..file.len() - 1].to_vec()), "one byte cut");
        // Cut exactly at a chunk boundary: the remaining last chunk was not flagged as last.
        assert!(
            damaged(file[..HEADER_LEN + 2 * (CHUNK + TAG)].to_vec()),
            "cut at a chunk"
        );
        assert!(damaged(file[..HEADER_LEN].to_vec()), "header only");
        assert!(damaged(file[..10].to_vec()), "magic cut");

        let mut swapped = file.clone();
        let (a, b) = (HEADER_LEN, HEADER_LEN + CHUNK + TAG);
        let first = swapped[a..b].to_vec();
        let second = swapped[b..b + CHUNK + TAG].to_vec();
        swapped[a..b].copy_from_slice(&second);
        swapped[b..b + CHUNK + TAG].copy_from_slice(&first);
        assert!(damaged(swapped), "reordered chunks");
    }

    #[test]
    fn a_crafted_cost_is_refused_before_any_work() {
        let key = new_key(PW, TEST_COST).unwrap();
        let mut file = sealed(b"x", &key);
        let at = MAGIC.len();
        file[at..at + 4].copy_from_slice(&(4u32 << 20).to_le_bytes()); // 4 GiB
        assert!(matches!(open(&file, PW), Err(AppError::NotABackup(_))));
    }

    #[test]
    fn the_size_limit_applies_to_the_plaintext() {
        let key = new_key(PW, TEST_COST).unwrap();
        let file = sealed(&[0u8; 1000], &key);
        let mut out = Vec::new();
        assert!(decrypt(&mut &file[..], &mut out, PW, 999).is_err());
    }

    #[test]
    fn a_short_backup_password_is_refused() {
        assert!(new_key("short", TEST_COST).is_err());
    }
}
