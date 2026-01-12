use anyhow::Result;
use quinn::{ClientConfig, Endpoint};
use rustls::client::danger::{ServerCertVerifier, ServerCertVerified, HandshakeSignatureValid};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig as TlsClientConfig, DigitallySignedStruct, SignatureScheme};
use std::sync::Arc;
use http::Request;

#[tokio::main]
async fn main() -> Result<()> {
    // Required by rustls
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .unwrap();


    let mut tls_config = TlsClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SkipCertVerification))
        .with_no_client_auth();
    
    tls_config.alpn_protocols = vec![b"h3".to_vec()];

    let client_config = ClientConfig::new(Arc::new(
        quinn::crypto::rustls::QuicClientConfig::try_from(tls_config)?,
    ));

   
    let mut endpoint = Endpoint::client("0.0.0.0:0".parse()?)?;
    endpoint.set_default_client_config(client_config);

   

    println!("Connecting to https://127.0.0.1:4433...");
    let conn = endpoint
        .connect("127.0.0.1:4433".parse()?, "localhost")?
        .await?;
    
    println!("Connected!");

    let (mut driver, mut send_request) = h3::client::new(h3_quinn::Connection::new(conn)).await?;

    // Spawn driver task
    let _driver_handle = tokio::spawn(async move {
        let e = std::future::poll_fn(|cx| driver.poll_close(cx)).await;
        eprintln!("H3 driver closed: {:?}", e);
    });

    
    let paths = ["/", "/test", "/health"];
    
    for path in paths {
        println!("\n--- Sending request to {} ---", path);
        
        let req = Request::builder()
            .uri(path)
            .header("host", "localhost")
            .body(())?;

        let mut stream = send_request.send_request(req).await?;
        stream.finish().await?;

        let response = stream.recv_response().await?;
        println!("Status: {}", response.status());

        
        let mut body = Vec::new();
        while let Some(mut chunk) = stream.recv_data().await? {
            use bytes::Buf;
            let bytes = chunk.copy_to_bytes(chunk.remaining());
            body.extend_from_slice(&bytes);
        }

        println!("Body: {}", String::from_utf8_lossy(&body));
    }

    endpoint.wait_idle().await;
    println!("\nAll requests completed successfully!");
    Ok(())
}

        

#[derive(Debug)]
struct SkipCertVerification;

impl ServerCertVerifier for SkipCertVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::RSA_PKCS1_SHA256,
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::RSA_PSS_SHA256,
            SignatureScheme::ED25519,
        ]
    }
}
