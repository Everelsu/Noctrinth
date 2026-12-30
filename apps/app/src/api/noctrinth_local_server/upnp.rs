use std::net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::time::Duration;

use tauri_plugin_http::reqwest::{Client, Url};

use super::models::NetworkCheckResult;
use super::runtime;

const SSDP_ADDR: &str = "239.255.255.250:1900";
const SERVICE_TYPES: &[&str] = &[
    "urn:schemas-upnp-org:service:WANIPConnection:2",
    "urn:schemas-upnp-org:service:WANIPConnection:1",
    "urn:schemas-upnp-org:service:WANPPPConnection:1",
];

struct IgdGateway {
    control_url: String,
    service_type: String,
}

fn ssdp_discover_locations() -> Vec<String> {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = socket.set_write_timeout(Some(Duration::from_millis(800)));

    let targets = [
        "urn:schemas-upnp-org:device:InternetGatewayDevice:1",
        "urn:schemas-upnp-org:device:InternetGatewayDevice:2",
        "urn:schemas-upnp-org:service:WANIPConnection:1",
    ];
    for st in targets {
        let req = format!(
            "M-SEARCH * HTTP/1.1\r\n\
             HOST: 239.255.255.250:1900\r\n\
             MAN: \"ssdp:discover\"\r\n\
             MX: 1\r\n\
             ST: {st}\r\n\r\n"
        );
        let _ = socket.send_to(req.as_bytes(), SSDP_ADDR);
    }

    let mut locations = Vec::new();
    let mut buf = [0u8; 4096];
    let deadline = std::time::Instant::now() + Duration::from_millis(1400);
    while std::time::Instant::now() < deadline {
        match socket.recv_from(&mut buf) {
            Ok((n, _)) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                for line in text.lines() {
                    if let Some((k, v)) = line.split_once(':')
                        && k.trim().eq_ignore_ascii_case("location")
                    {
                        let loc = v.trim().to_string();
                        if !loc.is_empty() && !locations.contains(&loc) {
                            locations.push(loc);
                        }
                    }
                }
            }
            Err(_) => break,
        }
    }
    locations
}

fn extract_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim())
}

fn parse_control_url(description_url: &str, xml: &str) -> Option<IgdGateway> {
    let base = Url::parse(description_url).ok()?;
    for service_type in SERVICE_TYPES {
        let mut rest = xml;
        while let Some(idx) = rest.find("<service>") {
            let after = &rest[idx + 9..];
            let Some(end) = after.find("</service>") else {
                break;
            };
            let block = &after[..end];
            if block.contains(service_type)
                && let Some(ctrl) = extract_tag(block, "controlURL")
                && let Ok(resolved) = base.join(ctrl)
            {
                return Some(IgdGateway {
                    control_url: resolved.to_string(),
                    service_type: (*service_type).to_string(),
                });
            }
            rest = &after[end + 10..];
        }
    }
    None
}

async fn discover_gateway(http: &Client) -> Option<IgdGateway> {
    let locations = tokio::task::spawn_blocking(ssdp_discover_locations)
        .await
        .ok()?;
    for loc in locations {
        if let Ok(resp) = http.get(&loc).timeout(Duration::from_secs(3)).send().await
            && let Ok(xml) = resp.text().await
            && let Some(gw) = parse_control_url(&loc, &xml)
        {
            return Some(gw);
        }
    }
    None
}

async fn soap_call(
    http: &Client,
    gw: &IgdGateway,
    action: &str,
    inner_xml: &str,
) -> anyhow::Result<String> {
    let body = format!(
        r#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/">
  <s:Body>
    <u:{action} xmlns:u="{service}">
      {inner_xml}
    </u:{action}>
  </s:Body>
</s:Envelope>"#,
        service = gw.service_type
    );
    let resp = http
        .post(&gw.control_url)
        .timeout(Duration::from_secs(4))
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPAction", format!("\"{}#{action}\"", gw.service_type))
        .body(body)
        .send()
        .await?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        anyhow::bail!("UPnP {action} failed with HTTP {status}");
    }
    Ok(text)
}

fn http_client() -> anyhow::Result<Client> {
    Ok(Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(5))
        .build()?)
}

pub async fn add_port_mapping(port: u16) -> anyhow::Result<()> {
    let lan_ip = runtime::detect_lan_ip().ok_or_else(|| anyhow::anyhow!("LAN IP not found"))?;
    let http = http_client()?;
    let gw = discover_gateway(&http)
        .await
        .ok_or_else(|| anyhow::anyhow!("UPnP router not found"))?;
    let args = format!(
        "<NewRemoteHost></NewRemoteHost>\
         <NewExternalPort>{port}</NewExternalPort>\
         <NewProtocol>TCP</NewProtocol>\
         <NewInternalPort>{port}</NewInternalPort>\
         <NewInternalClient>{lan_ip}</NewInternalClient>\
         <NewEnabled>1</NewEnabled>\
         <NewPortMappingDescription>Noctrinth Minecraft Server</NewPortMappingDescription>\
         <NewLeaseDuration>0</NewLeaseDuration>"
    );
    soap_call(&http, &gw, "AddPortMapping", &args).await?;
    Ok(())
}

pub async fn delete_port_mapping(port: u16) -> anyhow::Result<()> {
    let http = http_client()?;
    let gw = discover_gateway(&http)
        .await
        .ok_or_else(|| anyhow::anyhow!("UPnP router not found"))?;
    let args = format!(
        "<NewRemoteHost></NewRemoteHost>\
         <NewExternalPort>{port}</NewExternalPort>\
         <NewProtocol>TCP</NewProtocol>"
    );
    soap_call(&http, &gw, "DeletePortMapping", &args).await?;
    Ok(())
}

async fn get_external_ip(http: &Client, gw: &IgdGateway) -> Option<String> {
    let xml = soap_call(http, gw, "GetExternalIPAddress", "").await.ok()?;
    extract_tag(&xml, "NewExternalIPAddress")
        .filter(|ip| !ip.is_empty() && *ip != "0.0.0.0")
        .map(|s| s.to_string())
}

async fn detect_public_ip(http: &Client) -> Option<String> {
    let resp = http
        .get("https://api.ipify.org")
        .timeout(Duration::from_secs(3))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().await.ok()?;
    let trimmed = text.trim();
    if trimmed.parse::<std::net::IpAddr>().is_ok() {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn is_private_or_cgnat_ipv4(ip: &str) -> bool {
    let Ok(addr) = ip.parse::<Ipv4Addr>() else {
        return false;
    };
    let [a, b, _, _] = addr.octets();
    addr.is_private()
        || addr.is_loopback()
        || addr.is_link_local()
        || (a == 100 && (64..=127).contains(&b))
}

pub fn check_port_available(port: u16) -> bool {
    let addr: SocketAddr = ([0, 0, 0, 0], port).into();
    TcpListener::bind(addr).is_ok()
}

pub async fn check_network(port: u16, running: bool, try_map: bool) -> NetworkCheckResult {
    let lan_ip = runtime::detect_lan_ip();
    let port_available = if running {
        true
    } else {
        tokio::task::spawn_blocking(move || check_port_available(port))
            .await
            .unwrap_or(true)
    };

    let Ok(http) = http_client() else {
        return NetworkCheckResult {
            lan_ip,
            external_ip: None,
            public_ip: None,
            cgnat_suspected: false,
            upnp_available: false,
            upnp_mapped: false,
            port_available,
            message: Some("Failed to initialize network client".to_string()),
        };
    };

    let (gw, public_ip) = tokio::join!(discover_gateway(&http), detect_public_ip(&http));

    let Some(gw) = gw else {
        return NetworkCheckResult {
            lan_ip,
            external_ip: None,
            public_ip,
            cgnat_suspected: false,
            upnp_available: false,
            upnp_mapped: false,
            port_available,
            message: None,
        };
    };

    let external_ip = get_external_ip(&http, &gw).await;
    let cgnat_suspected = match (external_ip.as_deref(), public_ip.as_deref()) {
        (Some(wan), _) if is_private_or_cgnat_ipv4(wan) => true,
        (Some(wan), Some(pub_ip)) if wan != pub_ip => true,
        _ => false,
    };

    let mut upnp_mapped = false;
    let mut message = None;

    if try_map && let Some(ref ip) = lan_ip {
        let args = format!(
            "<NewRemoteHost></NewRemoteHost>\
             <NewExternalPort>{port}</NewExternalPort>\
             <NewProtocol>TCP</NewProtocol>\
             <NewInternalPort>{port}</NewInternalPort>\
             <NewInternalClient>{ip}</NewInternalClient>\
             <NewEnabled>1</NewEnabled>\
             <NewPortMappingDescription>Noctrinth Minecraft Server</NewPortMappingDescription>\
             <NewLeaseDuration>0</NewLeaseDuration>"
        );
        match soap_call(&http, &gw, "AddPortMapping", &args).await {
            Ok(_) => upnp_mapped = true,
            Err(err) => message = Some(err.to_string()),
        }
    }

    NetworkCheckResult {
        lan_ip,
        external_ip,
        public_ip,
        cgnat_suspected,
        upnp_available: true,
        upnp_mapped,
        port_available,
        message,
    }
}
