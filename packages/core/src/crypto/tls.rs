use std::sync::{Arc, Mutex};

use rcgen::generate_simple_self_signed;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{ClientConfig, DigitallySignedStruct, DistinguishedName, Error as RustlsError, ServerConfig, SignatureScheme};
use sha2::{Digest, Sha256};

use crate::error::{LocalSoundError, Result};

/// Uses `ring` explicitly to avoid CMake/NASM native build requirements across Windows and NDK.
#[allow(deprecated)]
fn ring_provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// Observed peer certificate uppercase SHA-256 fingerprint captured during TLS handshake.
pub type ObservedFingerprint = Arc<Mutex<Option<String>>>;

/// Computes the uppercase-hex SHA-256 digest of a DER-encoded X.509 certificate.
pub fn sha256_der_upper_hex(cert_der: &[u8]) -> String {
    let digest = Sha256::digest(cert_der);
    hex::encode_upper(digest)
}

/// Self-signed TLS identity certificate and private key owned by this node.
#[derive(Debug)]
pub struct IdentityCert {
    pub cert_der: CertificateDer<'static>,
    pub key_pkcs8_der: Vec<u8>,
    pub fingerprint: String,
}

impl Clone for IdentityCert {
    fn clone(&self) -> Self {
        Self {
            cert_der: self.cert_der.clone(),
            key_pkcs8_der: self.key_pkcs8_der.clone(),
            fingerprint: self.fingerprint.clone(),
        }
    }
}

impl IdentityCert {
    /// Generates an ephemeral self-signed X.509 identity certificate for LAN mTLS.
    pub fn generate_self_signed(common_name: &str) -> Result<Self> {
        let certified = generate_simple_self_signed(vec![common_name.to_string(), "localhost".to_string()])
            .map_err(|e| LocalSoundError::Crypto(e.to_string()))?;
        let cert_der = certified.cert.der().clone();
        let key_pkcs8_der = certified.key_pair.serialize_der();
        let fingerprint = sha256_der_upper_hex(cert_der.as_ref());
        Ok(Self {
            cert_der,
            key_pkcs8_der,
            fingerprint,
        })
    }

    pub fn private_key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_pkcs8_der.clone()))
    }
}

/// Accepts any syntactically valid self-signed client certificate at the TLS layer so the HTTPS
/// `/api/localsend/v2/register` handler can inspect its DER SHA-256 and return `HTTP 403` on mismatch.
#[derive(Debug)]
struct SelfSignedClientCertVerifier {
    algs: WebPkiSupportedAlgorithms,
}

impl SelfSignedClientCertVerifier {
    fn new() -> Self {
        Self {
            algs: ring_provider().signature_verification_algorithms,
        }
    }
}

impl ClientCertVerifier for SelfSignedClientCertVerifier {
    fn offer_client_auth(&self) -> bool {
        true
    }

    fn client_auth_mandatory(&self) -> bool {
        false
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> std::result::Result<ClientCertVerified, RustlsError> {
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, RustlsError> {
        verify_tls12_signature(message, cert, dss, &self.algs)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, RustlsError> {
        verify_tls13_signature(message, cert, dss, &self.algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algs.supported_schemes()
    }
}

/// Server-certificate pinning verifier for outbound LAN HTTPS requests.
#[derive(Debug)]
struct PinningServerCertVerifier {
    expected_fingerprint: Option<String>,
    observed_fingerprint: Arc<Mutex<Option<String>>>,
    algs: WebPkiSupportedAlgorithms,
}

impl PinningServerCertVerifier {
    fn new(expected_fingerprint: Option<String>) -> (Self, Arc<Mutex<Option<String>>>) {
        let observed = Arc::new(Mutex::new(None));
        (
            Self {
                expected_fingerprint,
                observed_fingerprint: Arc::clone(&observed),
                algs: ring_provider().signature_verification_algorithms,
            },
            observed,
        )
    }
}

impl ServerCertVerifier for PinningServerCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, RustlsError> {
        let actual = sha256_der_upper_hex(end_entity.as_ref());
        if let Ok(mut guard) = self.observed_fingerprint.lock() {
            *guard = Some(actual.clone());
        }
        if let Some(expected) = &self.expected_fingerprint
            && !actual.eq_ignore_ascii_case(expected)
        {
            return Err(RustlsError::General(format!(
                "TLS server fingerprint mismatch: expected {expected}, got {actual}"
            )));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, RustlsError> {
        verify_tls12_signature(message, cert, dss, &self.algs)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, RustlsError> {
        verify_tls13_signature(message, cert, dss, &self.algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algs.supported_schemes()
    }
}

/// Builds the `rustls::ServerConfig` for the HTTPS control plane using `ring`.
pub fn build_server_config(identity: &IdentityCert) -> Result<Arc<ServerConfig>> {
    let provider = Arc::new(ring_provider());
    let verifier = Arc::new(SelfSignedClientCertVerifier::new());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| LocalSoundError::Crypto(e.to_string()))?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![identity.cert_der.clone()], identity.private_key())
        .map_err(|e| LocalSoundError::Crypto(e.to_string()))?;
    Ok(Arc::new(config))
}

/// Builds a `rustls::ClientConfig` presenting `identity` as the client cert and optionally pinning
/// the remote server certificate's uppercase SHA-256 fingerprint.
pub fn build_client_config(
    identity: &IdentityCert,
    expected_server_fingerprint: Option<String>,
) -> Result<(Arc<ClientConfig>, ObservedFingerprint)> {
    let provider = Arc::new(ring_provider());
    let (verifier, observed) = PinningServerCertVerifier::new(expected_server_fingerprint);
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| LocalSoundError::Crypto(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_client_auth_cert(vec![identity.cert_der.clone()], identity.private_key())
        .map_err(|e| LocalSoundError::Crypto(e.to_string()))?;
    Ok((Arc::new(config), observed))
}
