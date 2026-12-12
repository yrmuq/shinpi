use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    manufacturer: String,
    model: String,
    #[serde(rename = "type")]
    kind: String,
    protocol: String,
    verification: String,
    evidence: Option<String>,
    service: Option<String>,
    #[serde(default)]
    receivers: Vec<Receiver>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receiver {
    bus: String,
    vid: String,
    pid: String,
    usage_page: String,
    usage: String,
    interface: Option<u8>,
    shared: Option<String>,
    #[serde(default)]
    identities: Vec<[u8; 2]>,
    product: Option<String>,
}

#[derive(Default)]
struct Route {
    spec: Option<(String, String, Option<String>, Option<u8>)>,
    models: BTreeSet<String>,
    ids: BTreeSet<[u8; 2]>,
    products: BTreeSet<String>,
}

fn profiles() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir("devices").unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(
                fs::read_dir(path)
                    .unwrap()
                    .map(|e| e.unwrap().path())
                    .filter(|p| p.extension().is_some_and(|s| s == "json")),
            );
        }
    }
    files.sort();
    files
}

fn label(value: &str) -> bool {
    !value.trim().is_empty() && !value.contains(['\n', '\r', '|', '<', '>', '[', ']'])
}

fn main() {
    println!("cargo:rerun-if-changed=devices");
    println!("cargo:rerun-if-env-changed=SHINPI_UPDATE_CATALOG");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut table=String::from("# Supported Devices\n\nThese profiles cover direct HID and Bluetooth RFCOMM access. Linux power_supply, BlueZ and UPower can also report devices outside this list. Shared receivers may show a family name. Each connection covers only the indicated mode.\n\n- **verified** means tested with Shinpi on hardware.\n- **upstream** means the linked source documents hardware testing for at least one listed connection. Shinpi has not verified it locally.\n- **experimental** means the model or protocol still needs hardware confirmation.\n\nSee the [profile guide](../devices/README.md) for matching rules and test instructions.\n\n| Manufacturer | Model | Type | Connection and VID:PID | Protocol | Verification |\n| --- | --- | --- | --- | --- | --- |\n");
    let mut rules = BTreeSet::new();
    let mut routes = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut services = BTreeMap::new();
    let mut entries = String::from("&[\n");
    for path in profiles() {
        let p: Profile = serde_json::from_slice(&fs::read(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let name = format!("{} {}", p.manufacturer, p.model);
        assert!(
            label(&p.model) && label(&p.manufacturer) && names.insert(name.to_lowercase()),
            "Invalid or duplicate model: {name}"
        );
        assert!(
            (p.receivers.is_empty() == p.service.is_some())
                && matches!(
                    p.kind.as_str(),
                    "Mouse" | "Keyboard" | "Gamepad" | "Headset" | "Other"
                ),
            "{name}: missing receiver or invalid type"
        );
        assert!(
            p.protocol.starts_with(|c: char| c.is_ascii_uppercase())
                && p.protocol.bytes().all(|c| c.is_ascii_alphanumeric()),
            "{name}: invalid protocol"
        );
        assert!(
            matches!(
                p.verification.as_str(),
                "verified" | "upstream" | "experimental"
            ),
            "{name}: invalid verification status"
        );
        let status = if let Some(source) = &p.evidence {
            assert!(
                source.starts_with("https://") && !source.contains(['\n', '(', ')', '|', ' ']),
                "{name}: invalid evidence link"
            );
            format!("[{}]({source})", p.verification)
        } else {
            assert_eq!(
                p.verification, "experimental",
                "{name}: hardware evidence required"
            );
            p.verification.clone()
        };
        let mut connections = BTreeSet::new();
        if let Some(uuid) = p.service {
            assert!(
                p.kind == "Headset"
                    && uuid.len() == 36
                    && uuid
                        .bytes()
                        .enumerate()
                        .all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) {
                            b == b'-'
                        } else {
                            b.is_ascii_hexdigit() && !b.is_ascii_uppercase()
                        }),
                "{name}: invalid service UUID"
            );
            assert!(
                services.insert(uuid, p.protocol.clone()).is_none(),
                "{name}: duplicate service UUID"
            );
            connections.insert("Bluetooth RFCOMM".into());
        }
        for r in p.receivers {
            let hex = |s: &str| {
                assert!(
                    s.len() == 4
                        && s.bytes()
                            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_lowercase()),
                    "{name}: expected four uppercase hex digits in {s}"
                );
                u16::from_str_radix(s, 16).unwrap()
            };
            let (vid, pid, page, usage) =
                (hex(&r.vid), hex(&r.pid), hex(&r.usage_page), hex(&r.usage));
            assert!(
                vid != 0 && pid != 0 && page != 0,
                "{name}: empty HID selector"
            );
            let bt = match r.bus.as_str() {
                "USB" => false,
                "Bluetooth" => true,
                _ => panic!("{name}: invalid bus"),
            };
            let key = (bt, vid, pid, page, usage);
            let route = routes.entry(key).or_insert_with(Route::default);
            let spec = (
                p.protocol.clone(),
                p.kind.clone(),
                r.shared.clone(),
                r.interface,
            );
            assert!(
                route
                    .spec
                    .as_ref()
                    .is_none_or(|old| old == &spec && r.shared.is_some())
                    && route.models.insert(name.clone()),
                "{name}: conflicting HID route {key:?}"
            );
            route.spec = Some(spec);
            for id in &r.identities {
                assert!(
                    matches!(p.protocol.as_str(), "Pulsar" | "Zaopin") && route.ids.insert(*id),
                    "{name}: duplicate or unsupported identity {id:?}"
                );
            }
            if let Some(product) = &r.product {
                assert!(
                    label(product) && route.products.insert(product.to_lowercase()),
                    "{name}: conflicting USB product"
                );
            }
            let fallback = r.shared.as_ref().unwrap_or(&name);
            assert!(label(fallback), "{name}: invalid shared name");
            writeln!(entries,"Profile{{bt:{bt}, vid:{vid}, pid:{pid}, page:{page}, usage:{usage}, interface:{:?}, protocol:Protocol::{}, kind:Kind::{}, name:{name:?}, fallback:{fallback:?}, ids:&{:?}, product:{:?}}},",r.interface,p.protocol,p.kind,r.identities,r.product).unwrap();
            connections.insert(format!("{} {:04X}:{:04X}", r.bus, vid, pid));
            rules.insert(if bt{
                format!("SUBSYSTEM==\"hidraw\", KERNELS==\"0005:{vid:04X}:{pid:04X}.*\", TAG+=\"uaccess\"")
            }else{
                format!("SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"{vid:04x}\", ATTRS{{idProduct}}==\"{pid:04x}\", TAG+=\"uaccess\"")
            });
        }
        writeln!(
            table,
            "| {} | [{}](../{}) | {} | {} | {} | {} |",
            p.manufacturer,
            p.model,
            path.display(),
            p.kind,
            connections.into_iter().collect::<Vec<_>>().join(", "),
            p.protocol,
            status
        )
        .unwrap();
    }
    let mut bluetooth = String::from("&[");
    for (uuid, protocol) in services {
        writeln!(bluetooth, "({uuid:?},Family::{protocol}),").unwrap();
    }
    bluetooth.push(']');
    fs::write(out.join("services.rs"), bluetooth).unwrap();
    assert!(!routes.is_empty());
    entries.push_str("]\n");
    fs::write(out.join("catalog.rs"), entries).unwrap();
    let rules=format!("# Generated from devices/. Install before 73-seat-late.rules for the active local seat.\n{}\n",rules.into_iter().collect::<Vec<_>>().join("\n"));
    for (path, text) in [
        ("packaging/70-shinpi.rules", rules),
        ("docs/devices.md", table),
    ] {
        fs::write(out.join(Path::new(path).file_name().unwrap()), &text).unwrap();
        if env::var("SHINPI_UPDATE_CATALOG").as_deref() == Ok("1")
            && fs::read_to_string(path).ok().as_ref() != Some(&text)
        {
            fs::write(path, text).unwrap();
        }
    }
}
