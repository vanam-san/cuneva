import { z } from 'zod'

/** Usernames treated as taken by the simulated async availability check. */
export const TAKEN_USERNAMES = ['admin', 'root', 'avery', 'uitemplate']

export async function isUsernameAvailable(name: string, delayMs = 400): Promise<boolean> {
  await new Promise((r) => setTimeout(r, delayMs))
  return !TAKEN_USERNAMES.includes(name.toLowerCase())
}

export const registrationSchema = z
  .object({
    username: z
      .string()
      .min(3, 'At least 3 characters')
      .max(16, 'At most 16 characters')
      .regex(/^[a-z0-9_]+$/, 'Lowercase letters, numbers and _ only'),
    email: z.string().email('Enter a valid email'),
    password: z
      .string()
      .min(8, 'At least 8 characters')
      .regex(/[A-Z]/, 'Include an uppercase letter')
      .regex(/[0-9]/, 'Include a number'),
    confirmPassword: z.string(),
    terms: z.literal(true, { errorMap: () => ({ message: 'You must accept the terms' }) }),
  })
  .refine((v) => v.password === v.confirmPassword, { message: 'Passwords do not match', path: ['confirmPassword'] })

export const checkoutSchema = z
  .object({
    fullName: z.string().min(2, 'Enter your name'),
    country: z.string().min(1, 'Select a country'),
    postalCode: z.string().min(3, 'Enter a postal code').max(10),
    delivery: z.enum(['standard', 'express', 'pickup']),
    address: z.string().optional(),
    pickupStore: z.string().optional(),
    gift: z.boolean().default(false),
    giftMessage: z.string().max(140, 'At most 140 characters').optional(),
  })
  .superRefine((v, ctx) => {
    if (v.delivery !== 'pickup' && !v.address?.trim()) ctx.addIssue({ code: 'custom', path: ['address'], message: 'Enter a delivery address' })
    if (v.delivery === 'pickup' && !v.pickupStore) ctx.addIssue({ code: 'custom', path: ['pickupStore'], message: 'Choose a store' })
  })

export const inviteSchema = z.object({
  team: z.string().min(2, 'Enter a team name'),
  members: z
    .array(z.object({ email: z.string().email('Enter a valid email'), role: z.enum(['viewer', 'editor', 'admin']) }))
    .min(1, 'Add at least one member')
    .max(8, 'At most 8 members')
    .refine((m) => new Set(m.map((x) => x.email.toLowerCase())).size === m.length, 'Each email can be invited once'),
})

export type RegistrationValues = z.infer<typeof registrationSchema>
export type CheckoutValues = z.infer<typeof checkoutSchema>
export type InviteValues = z.infer<typeof inviteSchema>

export const loginSchema = z.object({
  email: z.string().email('Enter a valid email'),
  password: z.string().min(8, 'At least 8 characters'),
  remember: z.boolean().default(true),
})

export const forgotSchema = z.object({ email: z.string().email('Enter a valid email') })

export const resetPasswordSchema = z
  .object({
    password: registrationSchema.innerType().shape.password,
    confirmPassword: z.string(),
  })
  .refine((v) => v.password === v.confirmPassword, { message: 'Passwords do not match', path: ['confirmPassword'] })

export const profileSchema = z.object({
  name: z.string().min(2, 'At least 2 characters').max(60),
  email: z.string().email('Enter a valid email'),
  bio: z.string().max(160, 'At most 160 characters').optional(),
})
