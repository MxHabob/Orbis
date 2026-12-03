use orbis_server::ApiDoc;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use utoipa::OpenApi;

fn main() {
    let doc = ApiDoc::openapi();
    let json = doc.to_json().expect("Failed to serialize OpenAPI document");

    let args: Vec<String> = std::env::args().collect();
    let paths: Vec<PathBuf> = if args.len() > 1 {
        vec![PathBuf::from(&args[1])]
    } else {
        vec![
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../packages/sdk/openapi.json"),
        ]
    };

    for path in paths {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).expect("Failed to create OpenAPI output directory");
            }
        }
        let mut file = File::create(&path).expect("Failed to create OpenAPI output file");
        file.write_all(json.as_bytes())
            .expect("Failed to write OpenAPI output file");
        println!("OpenAPI documentation exported to {}", path.display());
    }
}
