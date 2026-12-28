# nessa-hpke

Seals bytes to an X25519 public key and opens them with its private half: RFC
9180 base mode with DHKEM(X25519, HKDF-SHA256), HKDF-SHA256 and
ChaCha20-Poly1305, as the `hpke` crate implements it. A sealed value is the
32-byte ephemeral public key followed by the ciphertext and its 16-byte tag. O(n)
in the bytes sealed.

The caller supplies the entropy the ephemeral key is derived from, which must be
32 fresh random bytes for every seal, and names its use with `info` and `aad`.
The webhook inbox and the local vault's recovery lock are its users.
