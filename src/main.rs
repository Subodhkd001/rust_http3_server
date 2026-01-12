use anyhow::Result;
use quinn::{Endpoint, ServerConfig};
use rustls::ServerConfig as TlsServerConfig;
use std::sync::Arc;
use std::time::Instant; 

#[tokio::main]
async fn main() -> Result<()> {
    
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .unwrap();

    let cert = generate_self_signed_cert()?;
    let mut tls_config = TlsServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(cert.cert_chain, cert.private_key)?;
    
  
    tls_config.alpn_protocols = vec![b"h3".to_vec()];

    let server_config = ServerConfig::with_crypto(Arc::new(
        quinn::crypto::rustls::QuicServerConfig::try_from(tls_config)?,
    ));

    let endpoint = Endpoint::server(server_config, "127.0.0.1:4433".parse()?)?;

    println!("HTTP/3 Server listening on https://127.0.0.1:4433");

    while let Some(conn) = endpoint.accept().await {
        let conn = conn.await.unwrap();
        
        tokio::spawn(async move {
            let mut h3_conn = h3::server::Connection::new(h3_quinn::Connection::new(conn))
                .await
                .unwrap();
                
            loop {
                match h3_conn.accept().await {
                    
                    Ok(Some(req_resolver)) => {
                        tokio::spawn(async move {
                            
                            let start_time = Instant::now(); 

                            let (req, mut stream) = req_resolver.resolve_request().await.unwrap();
                            let path = req.uri().path().to_string(); 

                            let response_body = match path.as_str() {
                                "/" => "Hello from Http3",
                                "/test" => "Hello from Http3 test endpoint",
                                "/health" => "System Healthy",
                                _ => "404 Not Found",
                            };

                            let response = http::Response::builder()
                                .status(http::StatusCode::OK)
                                .header("Content-Type", "text/plain")
                                .body(())
                                .unwrap();

                            stream.send_response(response).await.unwrap();
                            stream.send_data(response_body.as_bytes()).await.unwrap();
                            stream.finish().await.unwrap();

                            
                            println!(
                                "⚡️ [200 OK] {} | Latency: {:?} | Protocol: {:?}", 
                                path, 
                                start_time.elapsed(),
                                req.version()
                            );
                        });
                    }
                    Err(e) => {
                        eprintln!("Error accepting stream: {}", e);
                        break;
                    }
                    Ok(None) => {
                        break;
                    }
                }
            }
        });
    }
    Ok(())
}

struct CertificateChain {
    cert_chain: Vec<rustls::pki_types::CertificateDer<'static>>,
    private_key: rustls::pki_types::PrivateKeyDer<'static>,
}

fn generate_self_signed_cert() -> Result<CertificateChain> {
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".to_string()])?;
    let private_key = rustls::pki_types::PrivateKeyDer::Pkcs8(cert.key_pair.serialize_der().into());
    let cert_chain = vec![cert.cert.der().clone()];

    Ok(CertificateChain {
        cert_chain,
        private_key,
    })
}