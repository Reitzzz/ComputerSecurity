//! Authenticated single-decryptor sessions with independent verification and delayed mask release.
//! Each actor owns its private state. The decryptor creates fresh encryption keys per session.

use aggregation_config::AggregationConfig;
use ahe_traits::{AheBase, AheEncrypt, AheKeygen, PartialDec, Recover};
use default_verifier::{DefaultVerifier, VerifierState};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use kahe_traits::{HasKahe, KaheBase, KaheKeygen, TrySecretKeyFrom, TrySecretKeyInto};
use messages::{ClientMessage, DecryptionRequestContribution, PartialDecryptionRequest};
use prng_traits::SecurePrng;
use proto_serialization_traits::{FromProto, ToProto};
use protobuf::prelude::*;
use rand::{rngs::OsRng, RngCore};
use secure_session_rust_proto::{
    SecureAuthorization, SecureClientPayload, SecureDecryptionResponse, SecureSetup,
    SecureSignedEnvelope,
};
use sha3::{Digest, Sha3_256};
use shell_ahe::ShellAhe;
use shell_kahe::ShellKahe;
use shell_parameters::create_shell_configs;
use shell_vahe::ShellVahe;
use single_decryptor::SingleDecryptor;
use single_thread_hkdf::SingleThreadHkdfPrng;
use status::StatusError;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use vahe_traits::{HasVahe, VerifiableEncrypt};
use verifier_traits::Verifier;

const SETUP_DOMAIN: &[u8] = b"WillowAuthenticatedSetup-v1\0";
const CLIENT_DOMAIN: &[u8] = b"WillowAuthenticatedClient-v1\0";
const AUTHORIZATION_DOMAIN: &[u8] = b"WillowDecryptionAuthorization-v1\0";
const RESPONSE_DOMAIN: &[u8] = b"WillowAuthorizedResponse-v1\0";

fn encoding_error(error: impl std::fmt::Display) -> StatusError {
    status::invalid_argument(&format!("Invalid secure session encoding: {error}"))
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha3_256::digest(bytes).into()
}

fn sign_payload(payload: Vec<u8>, domain: &[u8], key: &SigningKey) -> Result<Vec<u8>, StatusError> {
    let signature = key.sign(&[domain, &payload].concat());
    proto!(SecureSignedEnvelope { payload, signature: signature.to_bytes().to_vec() })
        .serialize()
        .map_err(encoding_error)
}

fn verify_envelope(
    envelope: &SecureSignedEnvelope,
    domain: &[u8],
    key: &VerifyingKey,
) -> Result<(), StatusError> {
    let signature = Signature::from_slice(envelope.signature()).map_err(encoding_error)?;
    key.verify_strict(&[domain, envelope.payload()].concat(), &signature)
        .map_err(|_| status::permission_denied("Invalid secure session signature"))
}

fn public_key(bytes: &[u8]) -> Result<VerifyingKey, StatusError> {
    let bytes = bytes
        .try_into()
        .map_err(|_| status::invalid_argument("Signing public key must contain 32 bytes"))?;
    VerifyingKey::from_bytes(bytes).map_err(encoding_error)
}

struct SessionCrypto {
    kahe: Rc<ShellKahe>,
    vahe: Rc<ShellVahe>,
    auxiliary: Rc<ShellAhe>,
    expected_polynomials: usize,
    expected_kahe_polynomials: usize,
    kahe_log_n: i32,
    ahe_log_n: i32,
}

impl SessionCrypto {
    fn new(config: &AggregationConfig) -> Result<Self, StatusError> {
        if config.key_id.is_empty()
            || config.max_number_of_decryptors != 1
            || config.max_decryptor_dropouts != 0
        {
            return Err(status::invalid_argument(
                "Secure sessions require a nonempty session ID and one decryptor",
            ));
        }
        let (kahe_config, ahe_config) = create_shell_configs(config)?;
        let expected_polynomials =
            (1usize << kahe_config.log_n).div_ceil(1usize << ahe_config.log_n);
        let expected_kahe_polynomials = kahe_config.num_public_polynomials;
        let auxiliary_context = [b"WillowMaskEncryption-v1\0".as_slice(), &config.key_id].concat();
        Ok(Self {
            kahe_log_n: kahe_config.log_n as i32,
            ahe_log_n: ahe_config.log_n as i32,
            kahe: Rc::new(ShellKahe::new(kahe_config, &config.key_id)?),
            vahe: Rc::new(ShellVahe::new(ahe_config.clone(), &config.key_id)?),
            auxiliary: Rc::new(ShellAhe::new(ahe_config, &auxiliary_context)?),
            expected_polynomials,
            expected_kahe_polynomials,
        })
    }
}

struct SessionContext {
    crypto: SessionCrypto,
    config: AggregationConfig,
    minimum_clients: usize,
    clients: Vec<VerifyingKey>,
    verifier_key: VerifyingKey,
    decryptor_key: VerifyingKey,
    setup_digest: [u8; 32],
    main_public_key: <ShellVahe as AheBase>::PublicKey,
    mask_public_key: <ShellAhe as AheBase>::PublicKey,
}

impl HasKahe for SessionContext {
    type Kahe = ShellKahe;
    fn kahe(&self) -> &ShellKahe {
        &self.crypto.kahe
    }
}

impl HasVahe for SessionContext {
    type Vahe = ShellVahe;
    fn vahe(&self) -> &ShellVahe {
        &self.crypto.vahe
    }
}

impl SessionContext {
    fn from_setup(
        setup: &SecureSetup,
        setup_digest: [u8; 32],
        decryptor_key: VerifyingKey,
        crypto: SessionCrypto,
    ) -> Result<Self, StatusError> {
        let config = AggregationConfig::from_proto(setup.config(), ())?;
        let clients: Vec<_> =
            setup.client_keys().iter().map(public_key).collect::<Result<_, _>>()?;
        let minimum_clients = setup.minimum_clients() as usize;
        if minimum_clients < 2
            || minimum_clients > clients.len()
            || clients.len() as i64 > config.max_number_of_clients
        {
            return Err(status::invalid_argument("Invalid authenticated client threshold"));
        }
        let unique: std::collections::BTreeSet<_> =
            clients.iter().map(VerifyingKey::to_bytes).collect();
        if unique.len() != clients.len() {
            return Err(status::invalid_argument("Client identity keys must be distinct"));
        }
        Ok(Self {
            main_public_key: <ShellVahe as AheBase>::PublicKey::from_proto(
                setup.public_key(),
                crypto.vahe.as_ref(),
            )?,
            mask_public_key: <ShellAhe as AheBase>::PublicKey::from_proto(
                setup.mask_public_key(),
                crypto.auxiliary.as_ref(),
            )?,
            crypto,
            config,
            minimum_clients,
            clients,
            verifier_key: public_key(setup.verifier_key())?,
            decryptor_key,
            setup_digest,
        })
    }

    fn open(
        encoded: &[u8],
        decryptor_key: VerifyingKey,
        expected_session_id: &[u8],
    ) -> Result<Self, StatusError> {
        let envelope = SecureSignedEnvelope::parse(encoded).map_err(encoding_error)?;
        verify_envelope(&envelope, SETUP_DOMAIN, &decryptor_key)?;
        let setup = SecureSetup::parse(envelope.payload()).map_err(encoding_error)?;
        let config = AggregationConfig::from_proto(setup.config(), ())?;
        if config.key_id != expected_session_id {
            return Err(status::permission_denied("Setup belongs to a different session"));
        }
        let crypto = SessionCrypto::new(&config)?;
        Self::from_setup(&setup, digest(envelope.payload()), decryptor_key, crypto)
    }

    fn read_client(
        &self,
        encoded: &[u8],
    ) -> Result<
        (u32, ClientMessage<ShellKahe, ShellVahe>, <ShellAhe as AheBase>::Ciphertext),
        StatusError,
    > {
        let envelope = SecureSignedEnvelope::parse(encoded).map_err(encoding_error)?;
        let payload = SecureClientPayload::parse(envelope.payload()).map_err(encoding_error)?;
        let id = payload.client_id();
        let key = self
            .clients
            .get(id as usize)
            .ok_or_else(|| status::permission_denied("Unknown client identity"))?;
        verify_envelope(&envelope, CLIENT_DOMAIN, key)?;
        if payload.setup_digest() != self.setup_digest {
            return Err(status::permission_denied(
                "Client contribution belongs to a different session",
            ));
        }
        let wire_message = payload.message();
        let ahe = wire_message.ahe_ciphertext();
        let mask_wire = payload.mask_ciphertext();
        if wire_message
            .kahe_ciphertext()
            .poly()
            .iter()
            .any(|poly| poly.log_n() != self.crypto.kahe_log_n || !poly.is_ntt())
            || ahe
                .component_a()
                .poly()
                .iter()
                .chain(ahe.component_b().poly().iter())
                .chain(mask_wire.component_a().poly().iter())
                .chain(mask_wire.component_b().poly().iter())
                .any(|poly| poly.log_n() != self.crypto.ahe_log_n || !poly.is_ntt())
        {
            return Err(status::invalid_argument(
                "Ciphertext polynomial ring does not match the session",
            ));
        }
        let message = ClientMessage::from_proto(payload.message(), self)?;
        if message.nonce != id.to_be_bytes()
            || message.ahe_ciphertext.component_a.0.len() != self.crypto.expected_polynomials
            || message.ahe_ciphertext.component_b.0.len() != self.crypto.expected_polynomials
            || message.kahe_ciphertext.0.len() != self.crypto.expected_kahe_polynomials
        {
            return Err(status::invalid_argument(
                "Client nonce or ciphertext dimension does not match the session",
            ));
        }
        let mask = <ShellAhe as AheBase>::Ciphertext::from_proto(
            payload.mask_ciphertext(),
            self.crypto.auxiliary.as_ref(),
        )?;
        if mask.component_a.0.len() != 1 || mask.component_b.0.len() != 1 {
            return Err(status::invalid_argument("Mask ciphertext must encode one seed"));
        }
        Ok((id, message, mask))
    }

    fn read_authorization(&self, encoded: &[u8]) -> Result<SecureAuthorization, StatusError> {
        let envelope = SecureSignedEnvelope::parse(encoded).map_err(encoding_error)?;
        verify_envelope(&envelope, AUTHORIZATION_DOMAIN, &self.verifier_key)?;
        let authorization =
            SecureAuthorization::parse(envelope.payload()).map_err(encoding_error)?;
        let ids: Vec<_> = authorization.client_ids().iter().collect();
        if authorization.setup_digest() != self.setup_digest
            || ids.len() < self.minimum_clients
            || authorization.contribution_digests().len() != ids.len()
            || authorization.contribution_digests().iter().any(|value| value.len() != 32)
            || ids.len() > self.clients.len()
            || !ids.windows(2).all(|pair| pair[0] < pair[1])
            || ids.iter().any(|id| *id as usize >= self.clients.len())
        {
            return Err(status::permission_denied(
                "Authorization violates the session or participation threshold",
            ));
        }
        Ok(authorization)
    }
}

pub struct SecureClient {
    context: SessionContext,
    identity: SigningKey,
    client_id: u32,
}

impl SecureClient {
    pub fn new(
        setup: &[u8],
        trusted_decryptor: VerifyingKey,
        session_id: &[u8],
        client_id: u32,
        identity: SigningKey,
    ) -> Result<Self, StatusError> {
        let context = SessionContext::open(setup, trusted_decryptor, session_id)?;
        if context.clients.get(client_id as usize) != Some(&identity.verifying_key()) {
            return Err(status::permission_denied(
                "Signing key does not match the enrolled client",
            ));
        }
        Ok(Self { context, identity, client_id })
    }

    pub fn contribute(&self, plaintext: &HashMap<&str, &[u64]>) -> Result<Vec<u8>, StatusError> {
        for (id, values) in plaintext {
            let (length, bound) = self
                .context
                .config
                .vector_lengths_and_bounds
                .get(*id)
                .ok_or_else(|| status::invalid_argument("Unknown input vector"))?;
            if values.len() > *length as usize || values.iter().any(|value| *value > *bound as u64)
            {
                return Err(status::invalid_argument("Input exceeds the session vector bounds"));
            }
        }
        let mut prng = SingleThreadHkdfPrng::create(&SingleThreadHkdfPrng::generate_seed()?)?;
        let mut mask_seed = [0u8; 32];
        OsRng.fill_bytes(&mut mask_seed);
        let key = self.context.crypto.kahe.key_gen(&mut prng)?;
        let kahe_ciphertext = self.context.crypto.kahe.encrypt_masked(
            plaintext,
            &key,
            &mut prng,
            Some(&mask_seed),
            &self.context.setup_digest,
        )?;
        let nonce = self.client_id.to_be_bytes();
        let (ahe_ciphertext, proof) = self.context.crypto.vahe.verifiable_encrypt(
            &self.context.crypto.kahe.try_secret_key_into(key)?,
            &self.context.main_public_key,
            &nonce,
            &mut prng,
        )?;
        let message =
            ClientMessage { kahe_ciphertext, ahe_ciphertext, proof, nonce: nonce.to_vec() };
        let seed_values = mask_seed.iter().map(|byte| i64::from(*byte)).collect();
        let (mask_ciphertext, _) = self.context.crypto.auxiliary.encrypt(
            &seed_values,
            &self.context.mask_public_key,
            &mut prng,
        )?;
        let payload = proto!(SecureClientPayload {
            setup_digest: self.context.setup_digest.to_vec(),
            client_id: self.client_id,
            message: message.to_proto(&self.context)?,
            mask_ciphertext: mask_ciphertext.to_proto(self.context.crypto.auxiliary.as_ref())?,
        })
        .serialize()
        .map_err(encoding_error)?;
        sign_payload(payload, CLIENT_DOMAIN, &self.identity)
    }
}

pub struct SecureVerifier {
    context: SessionContext,
    identity: SigningKey,
    authorization: Option<Vec<u8>>,
}

impl SecureVerifier {
    pub fn new(
        setup: &[u8],
        trusted_decryptor: VerifyingKey,
        session_id: &[u8],
        identity: SigningKey,
    ) -> Result<Self, StatusError> {
        let context = SessionContext::open(setup, trusted_decryptor, session_id)?;
        if context.verifier_key != identity.verifying_key() {
            return Err(status::permission_denied(
                "Signing key does not match the session verifier",
            ));
        }
        Ok(Self { context, identity, authorization: None })
    }

    pub fn authorize(&mut self, messages: &[Vec<u8>]) -> Result<Vec<u8>, StatusError> {
        if self.authorization.is_some() {
            return Err(status::failed_precondition(
                "This verifier has already finalized its session",
            ));
        }
        let mut contributions = Vec::new();
        for encoded in messages {
            match self.context.read_client(encoded) {
                Ok((id, message, _)) => contributions.push((
                    (id, digest(encoded)),
                    DecryptionRequestContribution {
                        partial_dec_ciphertext: message.ahe_ciphertext.component_a,
                        proof: message.proof,
                        nonce: message.nonce,
                    },
                )),
                Err(error) => eprintln!("Rejected authenticated contribution: {error}"),
            }
        }
        contributions.sort_by_key(|((id, _), _)| *id);
        let (ids, inputs): (Vec<_>, Vec<_>) = contributions.into_iter().unzip();
        let verifier = DefaultVerifier { vahe: Rc::clone(&self.context.crypto.vahe) };
        let mut state = VerifierState::default();
        let mut accepted = Vec::new();
        let mut accepted_digests = Vec::new();
        for ((id, contribution_digest), verified) in
            ids.into_iter().zip(verifier.verify_batch(inputs))
        {
            if let Some(verified) = verified {
                if verified.include(&mut state).is_ok() {
                    accepted.push(id);
                    accepted_digests.push(contribution_digest.to_vec());
                }
            }
        }
        if accepted.len() < self.context.minimum_clients {
            return Err(status::failed_precondition("Too few distinct valid enrolled clients"));
        }
        let request = verifier.create_partial_decryption_request(state)?;
        let payload = proto!(SecureAuthorization {
            setup_digest: self.context.setup_digest.to_vec(),
            client_ids: accepted.into_iter(),
            contribution_digests: accepted_digests.into_iter(),
            ciphertext: request
                .partial_dec_ciphertext
                .to_proto(self.context.crypto.vahe.as_ref())?,
        })
        .serialize()
        .map_err(encoding_error)?;
        let authorization = sign_payload(payload, AUTHORIZATION_DOMAIN, &self.identity)?;
        self.authorization = Some(authorization.clone());
        Ok(authorization)
    }
}

pub struct SecureDecryptor {
    context: SessionContext,
    decryptor: SingleDecryptor<ShellVahe>,
    state: decryptor::DecryptorState<ShellVahe>,
    mask_secret: <ShellAhe as AheBase>::SecretKeyShare,
    identity: SigningKey,
    setup: Vec<u8>,
    completed: Option<(Vec<u8>, Vec<u8>)>,
}

impl SecureDecryptor {
    pub fn new(
        config: AggregationConfig,
        minimum_clients: usize,
        verifier_key: VerifyingKey,
        clients: &[VerifyingKey],
        identity: SigningKey,
    ) -> Result<Self, StatusError> {
        let crypto = SessionCrypto::new(&config)?;
        let decryptor = SingleDecryptor::new_with_randomly_generated_seed(Rc::clone(&crypto.vahe))?;
        let mut state = decryptor::DecryptorState::default();
        let main_public_key = decryptor.create_public_key(&mut state)?;
        let mut prng = SingleThreadHkdfPrng::create(&SingleThreadHkdfPrng::generate_seed()?)?;
        let (mask_secret, mask_share, _) = crypto.auxiliary.key_gen(&mut prng)?;
        let mask_public_key = crypto.auxiliary.aggregate_public_key_shares(&[mask_share])?;
        let setup_proto = proto!(SecureSetup {
            config: config.to_proto(())?,
            minimum_clients: minimum_clients as u64,
            verifier_key: verifier_key.to_bytes().to_vec(),
            client_keys: clients.iter().map(|key| key.to_bytes().to_vec()),
            public_key: main_public_key.to_proto(crypto.vahe.as_ref())?,
            mask_public_key: mask_public_key.to_proto(crypto.auxiliary.as_ref())?,
        });
        let payload = setup_proto.serialize().map_err(encoding_error)?;
        let context = SessionContext::from_setup(
            &setup_proto,
            digest(&payload),
            identity.verifying_key(),
            crypto,
        )?;
        let setup = sign_payload(payload, SETUP_DOMAIN, &identity)?;
        Ok(Self { context, decryptor, state, mask_secret, identity, setup, completed: None })
    }

    pub fn setup(&self) -> &[u8] {
        &self.setup
    }

    pub fn decrypt(&mut self, authorization: &[u8]) -> Result<Vec<u8>, StatusError> {
        if let Some((previous, response)) = &self.completed {
            return if previous == authorization {
                Ok(response.clone())
            } else {
                Err(status::failed_precondition(
                    "This session has already authorized a different aggregate",
                ))
            };
        }
        let request = self.context.read_authorization(authorization)?;
        let ciphertext = <ShellVahe as AheBase>::PartialDecCiphertext::from_proto(
            request.ciphertext(),
            self.context.crypto.vahe.as_ref(),
        )?;
        if ciphertext.0.len() != self.context.crypto.expected_polynomials {
            return Err(status::invalid_argument("Authorized ciphertext has the wrong dimension"));
        }
        let response = self.decryptor.handle_partial_decryption_request(
            PartialDecryptionRequest {
                partial_dec_ciphertext: ciphertext,
                aggregation_config: None,
            },
            &mut self.state,
        )?;
        let payload = proto!(SecureDecryptionResponse {
            authorization_digest: digest(authorization).to_vec(),
            partial_decryption: response
                .partial_decryption
                .to_proto(self.context.crypto.vahe.as_ref())?,
            mask_secret_key: self.mask_secret.to_proto(self.context.crypto.auxiliary.as_ref())?,
        })
        .serialize()
        .map_err(encoding_error)?;
        let encoded = sign_payload(payload, RESPONSE_DOMAIN, &self.identity)?;
        self.completed = Some((authorization.to_vec(), encoded.clone()));
        Ok(encoded)
    }
}

pub struct SecureServer {
    context: SessionContext,
}

impl SecureServer {
    pub fn new(
        setup: &[u8],
        trusted_decryptor: VerifyingKey,
        session_id: &[u8],
    ) -> Result<Self, StatusError> {
        Ok(Self { context: SessionContext::open(setup, trusted_decryptor, session_id)? })
    }

    pub fn recover(
        &self,
        messages: &[Vec<u8>],
        authorization: &[u8],
        response: &[u8],
    ) -> Result<HashMap<String, Vec<u64>>, StatusError> {
        let authorized = self.context.read_authorization(authorization)?;
        let envelope = SecureSignedEnvelope::parse(response).map_err(encoding_error)?;
        verify_envelope(&envelope, RESPONSE_DOMAIN, &self.context.decryptor_key)?;
        let response =
            SecureDecryptionResponse::parse(envelope.payload()).map_err(encoding_error)?;
        if response.authorization_digest() != digest(authorization) {
            return Err(status::permission_denied(
                "Decryption response belongs to a different aggregate",
            ));
        }
        let mut available = BTreeMap::new();
        for encoded in messages {
            if let Ok((id, message, mask)) = self.context.read_client(encoded) {
                available.insert((id, digest(encoded).to_vec()), (message, mask));
            }
        }
        let mut selected = Vec::new();
        for (id, contribution_digest) in
            authorized.client_ids().iter().zip(authorized.contribution_digests().iter())
        {
            selected.push(available.remove(&(id, contribution_digest.to_vec())).ok_or_else(
                || status::failed_precondition("Missing an authorized client contribution"),
            )?);
        }
        let (first, _) = &selected[0];
        let mut long_ciphertext = first.kahe_ciphertext.clone();
        let mut short_ciphertext = first.ahe_ciphertext.clone();
        for (message, _) in &selected[1..] {
            self.context
                .crypto
                .kahe
                .add_ciphertexts_in_place(&message.kahe_ciphertext, &mut long_ciphertext)?;
            self.context
                .crypto
                .vahe
                .add_ciphertexts_in_place(&message.ahe_ciphertext, &mut short_ciphertext)?;
        }
        let actual = short_ciphertext
            .component_a
            .to_proto(self.context.crypto.vahe.as_ref())?
            .serialize()
            .map_err(encoding_error)?;
        let expected = authorized.ciphertext().to_owned().serialize().map_err(encoding_error)?;
        if actual != expected {
            return Err(status::permission_denied(
                "Selected contributions do not match the authorized aggregate",
            ));
        }
        let partial = <ShellVahe as AheBase>::PartialDecryption::from_proto(
            response.partial_decryption(),
            self.context.crypto.vahe.as_ref(),
        )?;
        let key_values = vahe_traits::Recover::recover(
            self.context.crypto.vahe.as_ref(),
            &partial,
            &short_ciphertext.component_b,
            None,
        )?;
        let key = self.context.crypto.kahe.try_secret_key_from(key_values)?;
        let mask_secret = <ShellAhe as AheBase>::SecretKeyShare::from_proto(
            response.mask_secret_key(),
            self.context.crypto.auxiliary.as_ref(),
        )?;
        let mut prng = SingleThreadHkdfPrng::create(&SingleThreadHkdfPrng::generate_seed()?)?;
        let mut seeds = Vec::with_capacity(selected.len());
        for (_, mask) in selected {
            let partial = self.context.crypto.auxiliary.partial_decrypt(
                &mask.component_a,
                &mask_secret,
                &mut prng,
            )?;
            let values =
                self.context.crypto.auxiliary.recover(&partial, &mask.component_b, Some(32))?;
            let bytes: Vec<_> = values
                .into_iter()
                .map(|value| {
                    u8::try_from(value)
                        .map_err(|_| status::invalid_argument("Invalid recovered mask seed"))
                })
                .collect::<Result<_, _>>()?;
            seeds.push(
                bytes
                    .try_into()
                    .map_err(|_| status::invalid_argument("Invalid recovered mask seed length"))?,
            );
        }
        self.context.crypto.kahe.decrypt_masked(
            &long_ciphertext,
            &key,
            &seeds,
            &self.context.setup_digest,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> AggregationConfig {
        AggregationConfig {
            vector_lengths_and_bounds: HashMap::from([
                ("first".to_string(), (5, 10)),
                ("second".to_string(), (2, 10)),
            ]),
            max_number_of_decryptors: 1,
            max_number_of_clients: 3,
            max_decryptor_dropouts: 0,
            key_id: b"secure-session-test".to_vec(),
        }
    }

    fn signed_message(
        context: &SessionContext,
        identity: &SigningKey,
        encoded: &[u8],
        replacement_proof: Option<&[u8]>,
    ) -> Result<Vec<u8>, StatusError> {
        let (id, mut message, mask) = context.read_client(encoded)?;
        if let Some(other) = replacement_proof {
            message.proof = context.read_client(other)?.1.proof;
        }
        let payload = proto!(SecureClientPayload {
            setup_digest: context.setup_digest.to_vec(),
            client_id: id,
            message: message.to_proto(context)?,
            mask_ciphertext: mask.to_proto(context.crypto.auxiliary.as_ref())?,
        })
        .serialize()
        .map_err(encoding_error)?;
        sign_payload(payload, CLIENT_DOMAIN, identity)
    }

    #[test]
    fn authenticated_masked_aggregate_and_attack_rejection() -> Result<(), StatusError> {
        let started = std::time::Instant::now();
        let decryptor_key = SigningKey::generate(&mut OsRng);
        let verifier_key = SigningKey::generate(&mut OsRng);
        let clients: Vec<_> = (0..3).map(|_| SigningKey::generate(&mut OsRng)).collect();
        let trusted = decryptor_key.verifying_key();
        let enrolled: Vec<_> = clients.iter().map(SigningKey::verifying_key).collect();
        let mut decryptor = SecureDecryptor::new(
            config(),
            2,
            verifier_key.verifying_key(),
            &enrolled,
            decryptor_key.clone(),
        )?;
        let setup = decryptor.setup().to_vec();
        assert!(SecureServer::new(&setup, trusted, b"other-session").is_err());
        assert!(SecureServer::new(
            &setup,
            SigningKey::generate(&mut OsRng).verifying_key(),
            &config().key_id
        )
        .is_err());
        assert!(
            SecureClient::new(&setup, trusted, &config().key_id, 0, clients[1].clone()).is_err()
        );
        let mut verifier =
            SecureVerifier::new(&setup, trusted, &config().key_id, verifier_key.clone())?;
        let server = SecureServer::new(&setup, trusted, &config().key_id)?;
        let mut messages = Vec::new();
        for (id, identity) in clients.iter().enumerate() {
            let client =
                SecureClient::new(&setup, trusted, &config().key_id, id as u32, identity.clone())?;
            let first = [id as u64 + 1; 5];
            let second = [2u64; 1];
            assert!(client.contribute(&HashMap::from([("first", [11u64].as_slice())])).is_err());
            messages.push(client.contribute(&HashMap::from([
                ("first", first.as_slice()),
                ("second", second.as_slice()),
            ]))?);
        }
        assert!(verifier.authorize(&messages[..1]).is_err());
        assert!(verifier.authorize(&[messages[0].clone(), messages[0].clone()]).is_err());
        let forged = signed_message(&server.context, &clients[1], &messages[0], None)?;
        assert!(verifier.authorize(&[forged, messages[1].clone()]).is_err());

        for malformed_field in 0..3 {
            let envelope = SecureSignedEnvelope::parse(&messages[0]).map_err(encoding_error)?;
            let mut payload =
                SecureClientPayload::parse(envelope.payload()).map_err(encoding_error)?;
            match malformed_field {
                0 => payload.message_mut().kahe_ciphertext_mut().poly_mut().clear(),
                1 => {
                    payload.message_mut().ahe_ciphertext_mut().component_b_mut().poly_mut().clear()
                }
                _ => payload
                    .message_mut()
                    .kahe_ciphertext_mut()
                    .poly_mut()
                    .get_mut(0)
                    .unwrap()
                    .set_log_n(3),
            }
            let encoded = sign_payload(
                payload.serialize().map_err(encoding_error)?,
                CLIENT_DOMAIN,
                &clients[0],
            )?;
            assert!(verifier.authorize(&[encoded, messages[1].clone()]).is_err());
        }

        // A signed, well-formed proof for another nonce must fail before the genuine retry.
        let invalid =
            signed_message(&server.context, &clients[0], &messages[0], Some(&messages[1]))?;
        let inputs =
            vec![invalid, messages[2].clone(), messages[0].clone(), messages[0].clone(), vec![255]];
        let authorization = verifier.authorize(&inputs)?;
        assert!(verifier.authorize(&messages).is_err());
        let authorized = server.context.read_authorization(&authorization)?;
        assert_eq!(authorized.client_ids().iter().collect::<Vec<_>>(), vec![0, 2]);
        let envelope = SecureSignedEnvelope::parse(&authorization).map_err(encoding_error)?;
        let forged_authorization =
            sign_payload(envelope.payload().to_vec(), AUTHORIZATION_DOMAIN, &clients[0])?;
        assert!(decryptor.decrypt(&forged_authorization).is_err());

        // Fresh keys make even a reused external session ID a different session.
        let other_decryptor = SecureDecryptor::new(
            config(),
            2,
            verifier_key.verifying_key(),
            &enrolled,
            decryptor_key,
        )?;
        let mut other_session = SecureVerifier::new(
            other_decryptor.setup(),
            trusted,
            &config().key_id,
            verifier_key.clone(),
        )?;
        assert!(other_session.authorize(&messages).is_err());
        let mut other_messages = Vec::new();
        for (id, identity) in clients[..2].iter().enumerate() {
            let client = SecureClient::new(
                other_decryptor.setup(),
                trusted,
                &config().key_id,
                id as u32,
                identity.clone(),
            )?;
            other_messages.push(client.contribute(&HashMap::from([
                ("first", [1u64; 5].as_slice()),
                ("second", [0u64; 2].as_slice()),
            ]))?);
        }
        let cross_session = other_session.authorize(&other_messages)?;
        assert!(decryptor.decrypt(&cross_session).is_err());

        let response = decryptor.decrypt(&authorization)?;
        assert_eq!(response, decryptor.decrypt(&authorization)?);
        let mut other_verifier =
            SecureVerifier::new(&setup, trusted, &config().key_id, verifier_key)?;
        let other_authorization = other_verifier.authorize(&messages[1..])?;
        assert!(decryptor.decrypt(&other_authorization).is_err());
        assert!(server.recover(&messages, &other_authorization, &response).is_err());
        assert!(server.recover(&messages[..1], &authorization, &response).is_err());
        let result = server.recover(&inputs, &authorization, &response)?;
        assert_eq!(result["first"], vec![4; 5]);
        assert_eq!(result["second"], vec![4, 0]);
        println!("secure_session elapsed_ms={} setup_bytes={} client_bytes={} authorization_bytes={} response_bytes={}",
            started.elapsed().as_secs_f64() * 1000.0, setup.len(), messages[0].len(), authorization.len(), response.len());
        Ok(())
    }

    #[test]
    fn setup_threshold_and_identity_validation() {
        let decryptor = SigningKey::generate(&mut OsRng);
        let verifier = SigningKey::generate(&mut OsRng).verifying_key();
        let client = SigningKey::generate(&mut OsRng).verifying_key();
        assert!(SecureDecryptor::new(config(), 1, verifier, &[client], decryptor.clone()).is_err());
        assert!(SecureDecryptor::new(config(), 2, verifier, &[client, client], decryptor).is_err());
    }
}
