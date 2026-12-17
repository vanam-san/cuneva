//! Argon2id password verifier, stored as a PHC string (`$argon2id$v=19$m=…,t=…,p=…$salt$hash`).
//! The parameters travel inside the string, so they can be raised or lowered later without
//! locking anyone out: an old hash still verifies and is rebuilt at the next unlock.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};

use crate::error::{AppError, AppResult};

/// Shortest accepted password, in characters (Unicode scalar values, after NFC in the UI).
pub const MIN_PASSWORD_CHARS: usize = 8;
/// Longest accepted password, in bytes. Keeps one hash from being made arbitrarily slow.
pub const MAX_PASSWORD_BYTES: usize = 1024;

/// Argon2id cost: memory in KiB, passes and lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl Cost {
    /// Production cost (PROJECT_SHEET D11): 64 MiB, 3 passes, 1 lane. About 0.2 s on the x86_64
    /// emulator in Phase 0; aimed at about 0.5 s on a mid-range ARM phone.
    pub const DEFAULT: Self = Self {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: 1,
    };

    fn argon2(self) -> AppResult<Argon2<'static>> {
        let params = Params::new(self.memory_kib, self.passes, self.lanes, None)
            .map_err(|e| AppError::Invalid(format!("Argon2 parameters: {e}")))?;
        Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
    }
}

/// Reject a password that is too short or too long. The message is shown to the user.
pub fn check_new_password(password: &str) -> AppResult<()> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(AppError::Invalid(format!(
            "the password needs at least {MIN_PASSWORD_CHARS} characters"
        )));
    }
    if password.len() > MAX_PASSWORD_BYTES {
        return Err(AppError::Invalid(format!(
            "the password can be at most {MAX_PASSWORD_BYTES} bytes long"
        )));
    }
    Ok(())
}

/// Hash a password with a fresh random salt.
pub fn hash(password: &str, cost: Cost) -> AppResult<String> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt)
        .map_err(|e| AppError::Invalid(format!("no random source for the salt: {e}")))?;
    let salt = SaltString::encode_b64(&salt)
        .map_err(|e| AppError::Invalid(format!("salt encoding: {e}")))?;
    let started = std::time::Instant::now();
    let phc = cost
        .argon2()?
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AppError::Invalid(format!("password hashing failed: {e}")))?;
    log::info!("argon2id hash took {} ms", started.elapsed().as_millis());
    Ok(phc.to_string())
}

/// Derive `out.len()` bytes of key material from a password and salt with Argon2id (raw output,
/// no PHC string). Used for the backup key (`backup::crypt`).
pub fn derive_key(password: &str, salt: &[u8], cost: Cost, out: &mut [u8]) -> AppResult<()> {
    if password.len() > MAX_PASSWORD_BYTES {
        return Err(AppError::Invalid(format!(
            "the password can be at most {MAX_PASSWORD_BYTES} bytes long"
        )));
    }
    let params = Params::new(cost.memory_kib, cost.passes, cost.lanes, Some(out.len()))
        .map_err(|e| AppError::Invalid(format!("Argon2 parameters: {e}")))?;
    let started = std::time::Instant::now();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, out)
        .map_err(|e| AppError::Invalid(format!("key derivation failed: {e}")))?;
    log::info!(
        "argon2id key derivation took {} ms",
        started.elapsed().as_millis()
    );
    Ok(())
}

/// What a verification found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Wrong,
    /// Right password, hashed with the current cost.
    Right,
    /// Right password, but the stored hash uses another cost or algorithm: rebuild it.
    RightNeedsRehash,
}

/// Check a password against a stored PHC string. Too-long input is simply wrong (never hashed).
pub fn verify(password: &str, phc: &str, cost: Cost) -> AppResult<Verdict> {
    if password.len() > MAX_PASSWORD_BYTES {
        return Ok(Verdict::Wrong);
    }
    let parsed = PasswordHash::new(phc)
        .map_err(|e| AppError::Invalid(format!("stored password hash is unreadable: {e}")))?;
    // Verification uses the parameters inside the stored hash, compared in constant time.
    let started = std::time::Instant::now();
    let result = Argon2::default().verify_password(password.as_bytes(), &parsed);
    log::info!("argon2id verify took {} ms", started.elapsed().as_millis());
    match result {
        Ok(()) => Ok(if matches_cost(&parsed, cost) {
            Verdict::Right
        } else {
            Verdict::RightNeedsRehash
        }),
        Err(argon2::password_hash::Error::Password) => Ok(Verdict::Wrong),
        Err(e) => Err(AppError::Invalid(format!("password check failed: {e}"))),
    }
}

fn matches_cost(parsed: &PasswordHash<'_>, cost: Cost) -> bool {
    if parsed.algorithm != Algorithm::Argon2id.ident() {
        return false;
    }
    match Params::try_from(parsed) {
        Ok(p) => {
            p.m_cost() == cost.memory_kib && p.t_cost() == cost.passes && p.p_cost() == cost.lanes
        }
        Err(_) => false,
    }
}

#[cfg(test)]
pub(crate) const TEST_COST: Cost = Cost {
    memory_kib: 64,
    passes: 1,
    lanes: 1,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_and_wrong_passwords() {
        let phc = hash("correct horse", TEST_COST).unwrap();
        assert!(phc.starts_with("$argon2id$v=19$m=64,t=1,p=1$"));
        assert_eq!(
            verify("correct horse", &phc, TEST_COST).unwrap(),
            Verdict::Right
        );
        assert_eq!(
            verify("correct hors", &phc, TEST_COST).unwrap(),
            Verdict::Wrong
        );
        assert_eq!(verify("", &phc, TEST_COST).unwrap(), Verdict::Wrong);
    }

    #[test]
    fn each_hash_gets_its_own_salt() {
        let a = hash("same password", TEST_COST).unwrap();
        let b = hash("same password", TEST_COST).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn a_changed_cost_asks_for_a_rehash() {
        let phc = hash("correct horse", TEST_COST).unwrap();
        let higher = Cost {
            memory_kib: 128,
            ..TEST_COST
        };
        assert_eq!(
            verify("correct horse", &phc, higher).unwrap(),
            Verdict::RightNeedsRehash
        );
        assert_eq!(verify("wrong horse", &phc, higher).unwrap(), Verdict::Wrong);
    }

    #[test]
    fn the_production_cost_is_the_decided_one() {
        assert_eq!(
            Cost::DEFAULT,
            Cost {
                memory_kib: 65536,
                passes: 3,
                lanes: 1
            }
        );
        Cost::DEFAULT.argon2().unwrap();
    }

    #[test]
    fn password_rules() {
        assert!(check_new_password("1234567").is_err());
        check_new_password("12345678").unwrap();
        // Counted in characters, not bytes: eight characters of Devanagari pass.
        check_new_password("नमस्तेदुनि").unwrap();
        assert!(check_new_password(&"x".repeat(MAX_PASSWORD_BYTES + 1)).is_err());
        assert_eq!(
            verify(
                &"x".repeat(MAX_PASSWORD_BYTES + 1),
                "$argon2id$x",
                TEST_COST
            )
            .unwrap(),
            Verdict::Wrong
        );
    }

    #[test]
    fn an_unreadable_stored_hash_is_an_error_not_a_match() {
        assert!(verify("anything", "not a phc string", TEST_COST).is_err());
    }
}
