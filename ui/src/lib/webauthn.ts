/**
 * Pure-browser WebAuthn / FIDO2 helper for Touch ID, Face ID & hardware security keys.
 * Uses standard base64url encoding compatible with `crates/app-auth/src/webauthn.rs`.
 */

export interface PasskeyChallengePayload {
  challenge_id: string;
  challenge_b64: string;
  rp_id: string;
  timeout_ms: number;
  allow_credentials?: string[];
  exclude_credentials?: string[];
}

export interface PasskeyRegistrationFinishPayload {
  challenge_id: string;
  label: string;
  credential_id_b64: string;
  client_data_json_b64: string;
  attestation_object_b64: string;
}

export interface PasskeyAuthFinishPayload {
  challenge_id: string;
  credential_id_b64: string;
  authenticator_data_b64: string;
  client_data_json_b64: string;
  signature_b64: string;
}

export function isWebAuthnSupported(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.PublicKeyCredential !== "undefined" &&
    typeof navigator !== "undefined" &&
    typeof navigator.credentials?.create === "function" &&
    typeof navigator.credentials?.get === "function"
  );
}

export function base64UrlToBytes(input: string): Uint8Array {
  const padded = input.replace(/-/g, "+").replace(/_/g, "/");
  const padLen = (4 - (padded.length % 4)) % 4;
  const bin = atob(padded + "=".repeat(padLen));
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i += 1) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

export function bytesToBase64Url(input: ArrayBuffer | Uint8Array): string {
  const bytes = input instanceof Uint8Array ? input : new Uint8Array(input);
  let bin = "";
  for (let i = 0; i < bytes.length; i += 1) {
    bin += String.fromCharCode(bytes[i]);
  }
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

function toArrayBuffer(bytes: Uint8Array): ArrayBuffer {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  return copy.buffer;
}

export async function registerPasskeyWithBrowser(
  challenge: PasskeyChallengePayload,
  username: string,
  label: string,
): Promise<PasskeyRegistrationFinishPayload> {
  if (!isWebAuthnSupported()) {
    throw new Error("This browser does not support Touch ID or security-key passkeys.");
  }

  const userIdBytes = new TextEncoder().encode(username || "owner");
  const excludeCredentials: PublicKeyCredentialDescriptor[] = (
    challenge.exclude_credentials ?? []
  ).map((id) => ({
    type: "public-key",
    id: toArrayBuffer(base64UrlToBytes(id)),
  }));

  const created = await navigator.credentials.create({
    publicKey: {
      challenge: toArrayBuffer(base64UrlToBytes(challenge.challenge_b64)),
      rp: { name: "TrueFill", id: challenge.rp_id || window.location.hostname },
      user: {
        id: toArrayBuffer(userIdBytes),
        name: username || "owner",
        displayName: username || "TrueFill Owner",
      },
      pubKeyCredParams: [{ type: "public-key", alg: -7 }], // ES256 (P-256)
      timeout: challenge.timeout_ms || 60_000,
      attestation: "none",
      authenticatorSelection: {
        residentKey: "preferred",
        userVerification: "preferred",
      },
      excludeCredentials,
    },
  });

  if (!created || !(created instanceof PublicKeyCredential)) {
    throw new Error("Passkey registration was cancelled or returned no credential.");
  }
  const resp = created.response as AuthenticatorAttestationResponse;
  return {
    challenge_id: challenge.challenge_id,
    label: label.trim() || "Mac Touch ID",
    credential_id_b64: bytesToBase64Url(created.rawId),
    client_data_json_b64: bytesToBase64Url(resp.clientDataJSON),
    attestation_object_b64: bytesToBase64Url(resp.attestationObject),
  };
}

export async function authenticatePasskeyWithBrowser(
  challenge: PasskeyChallengePayload,
): Promise<PasskeyAuthFinishPayload> {
  if (!isWebAuthnSupported()) {
    throw new Error("This browser does not support Touch ID or security-key passkeys.");
  }

  const allowCredentials: PublicKeyCredentialDescriptor[] = (
    challenge.allow_credentials ?? []
  ).map((id) => ({
    type: "public-key",
    id: toArrayBuffer(base64UrlToBytes(id)),
  }));

  const assertion = await navigator.credentials.get({
    publicKey: {
      challenge: toArrayBuffer(base64UrlToBytes(challenge.challenge_b64)),
      rpId: challenge.rp_id || window.location.hostname,
      timeout: challenge.timeout_ms || 60_000,
      userVerification: "preferred",
      allowCredentials: allowCredentials.length > 0 ? allowCredentials : undefined,
    },
  });

  if (!assertion || !(assertion instanceof PublicKeyCredential)) {
    throw new Error("Passkey sign-in was cancelled.");
  }
  const resp = assertion.response as AuthenticatorAssertionResponse;
  return {
    challenge_id: challenge.challenge_id,
    credential_id_b64: bytesToBase64Url(assertion.rawId),
    authenticator_data_b64: bytesToBase64Url(resp.authenticatorData),
    client_data_json_b64: bytesToBase64Url(resp.clientDataJSON),
    signature_b64: bytesToBase64Url(resp.signature),
  };
}
