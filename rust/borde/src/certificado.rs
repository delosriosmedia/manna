//! Certificado propio para atender también por `https` (`server/core/cert.js`).
//!
//! Hay navegadores (los de muchos televisores) que convierten cualquier dirección en `https` y no abren una
//! página que solo se ofrezca por `http`. Como Manna vive en la red local, ninguna autoridad puede darle un
//! certificado: se hace uno a sí mismo. Se guarda en `<datos>/certificado/` con los mismos nombres que Manna web
//! (`manna.key`, `manna.crt`), así el que ya existe se reutiliza y los navegadores que lo aceptaron no preguntan otra vez.
use rcgen::{BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose, SanType};
use rustls::{
    crypto::ring::sign::any_supported_type,
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    sign::CertifiedKey,
};
use std::{
    fs, io,
    net::{IpAddr, Ipv4Addr},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use time::{Duration, OffsetDateTime};

// Más de esto, algunos sistemas lo rechazan aunque se acepte a mano.
const DIAS: i64 = 825;
const RENOVAR_ANTES_DIAS: i64 = 30;

pub struct Certificado {
    pub cadena: Vec<CertificateDer<'static>>,
    pub clave: PrivateKeyDer<'static>,
    /// `true` si se hizo uno nuevo en esta llamada.
    pub creado: bool,
}

fn otro(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

/// El guardado en `dir`, si sirve: la clave es de ese certificado y le queda más de un mes.
fn leer(dir: &Path) -> Option<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>)> {
    let cadena = CertificateDer::pem_slice_iter(&fs::read(dir.join("manna.crt")).ok()?).collect::<Result<Vec<_>, _>>().ok()?;
    let clave = PrivateKeyDer::from_pem_slice(&fs::read(dir.join("manna.key")).ok()?).ok()?;
    let firmante = any_supported_type(&clave).ok()?;
    CertifiedKey::new(cadena.clone(), firmante).keys_match().ok()?;
    let (_, parsed) = x509_parser::parse_x509_certificate(cadena.first()?).ok()?;
    let ahora = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    (parsed.validity().not_after.timestamp() - ahora > RENOVAR_ANTES_DIAS * 86_400).then_some((cadena, clave))
}

/// Lee el certificado guardado en `dir` o crea uno. Una vez creado no se cambia aunque cambie la dirección del
/// equipo: quien ya lo aceptó en su navegador tendría que aceptarlo otra vez. Solo se rehace si falta, si está
/// dañado o si le queda menos de un mes.
pub fn cargar(dir: &Path, nombres: &[String], ips: &[Ipv4Addr]) -> io::Result<Certificado> {
    if let Some((cadena, clave)) = leer(dir) {
        return Ok(Certificado { cadena, clave, creado: false });
    }
    let par = KeyPair::generate().map_err(otro)?;
    let mut params = CertificateParams::new(Vec::new()).map_err(otro)?;
    params.distinguished_name.push(rcgen::DnType::CommonName, "Manna");
    params.subject_alt_names = nombres
        .iter()
        .filter_map(|n| n.as_str().try_into().ok().map(SanType::DnsName))
        .chain(ips.iter().map(|ip| SanType::IpAddress(IpAddr::V4(*ip))))
        .collect();
    // Como el de Manna web: puede instalarse como autoridad de confianza.
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature, KeyUsagePurpose::KeyEncipherment, KeyUsagePurpose::KeyCertSign];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let ahora = OffsetDateTime::now_utc();
    // Un día de margen por relojes atrasados.
    params.not_before = ahora - Duration::days(1);
    params.not_after = ahora + Duration::days(DIAS);
    let cert = params.self_signed(&par).map_err(otro)?;

    fs::create_dir_all(dir)?;
    escribir_clave(&dir.join("manna.key"), &par.serialize_pem())?;
    fs::write(dir.join("manna.crt"), cert.pem())?;
    let clave = PrivatePkcs8KeyDer::from(par.serialize_der()).into();
    Ok(Certificado { cadena: vec![cert.der().clone()], clave, creado: true })
}

#[cfg(unix)]
fn escribir_clave(ruta: &Path, pem: &str) -> io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(ruta)?.write_all(pem.as_bytes())
}

#[cfg(not(unix))]
fn escribir_clave(ruta: &Path, pem: &str) -> io::Result<()> {
    fs::write(ruta, pem)
}
