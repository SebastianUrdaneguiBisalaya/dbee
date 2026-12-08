//! TLS that always verifies the server. A root certificate file replaces the
//! system's authorities.

use std::{path::Path, sync::Arc};

use dbee_core::{Error, Result};
use rustls::{
    ClientConfig, RootCertStore,
    crypto::ring,
    pki_types::{CertificateDer, pem::PemObject},
};
use rustls_platform_verifier::BuilderVerifierExt;
use tokio_rustls::TlsConnector;

pub(crate) fn connector(root_certificate: Option<&Path>) -> Result<TlsConnector> {
    // `ring` keeps the app small; rustls deprecates it only because it lacks
    // post-quantum key exchange, which aws-lc-rs would add.
    #[allow(deprecated)]
    let provider = Arc::new(ring::default_provider());
    let builder = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(tls_error)?;
    let config = match root_certificate {
        Some(path) => builder.with_root_certificates(authorities(path)?),
        None => builder.with_platform_verifier().map_err(tls_error)?,
    };
    Ok(TlsConnector::from(Arc::new(config.with_no_client_auth())))
}

fn authorities(path: &Path) -> Result<RootCertStore> {
    let unusable = |reason: String| Error::Connection {
        message: format!("cannot use the root certificate: {reason}"),
    };
    let mut store = RootCertStore::empty();
    for certificate in
        CertificateDer::pem_file_iter(path).map_err(|error| unusable(error.to_string()))?
    {
        let certificate = certificate.map_err(|error| unusable(error.to_string()))?;
        store
            .add(certificate)
            .map_err(|error| unusable(error.to_string()))?;
    }
    if store.is_empty() {
        return Err(unusable("the file holds no certificate".into()));
    }
    Ok(store)
}

fn tls_error(error: rustls::Error) -> Error {
    Error::Connection {
        message: format!("TLS setup failed: {error}"),
    }
}
