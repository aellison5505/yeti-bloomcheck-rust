use axum::{extract::State, routing::post, Json, Router};
use fastbloom::BloomFilter as FastBloomFilter;
use poppy_filters::BloomFilter as DcsoBloomFilter;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom},
    path::Path,
    sync::Arc,
};

#[derive(Deserialize, Debug)]
struct CheckRequest {
    #[serde(alias = "observables")]
    values: Vec<String>,
}

#[derive(Serialize)]
struct BloomHit {
    value: String,
    hits: Vec<String>,
}

enum UnifiedBloomFilter {
    FastBloom(FastBloomFilter),
    Dcso(DcsoBloomFilter),
}

impl UnifiedBloomFilter {
    fn from_path(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let mut file = File::open(path)?;

        // Peek at the first byte: '{' indicates JSON (fastbloom), otherwise DCSO binary
        let mut first_byte = [0u8; 1];
        file.read_exact(&mut first_byte)?;
        file.seek(SeekFrom::Start(0))?;

        let mut reader = BufReader::new(file);

        if first_byte == *b"{" {
            let filter: FastBloomFilter = serde_json::from_reader(reader)?;
            Ok(Self::FastBloom(filter))
        } else {
            let filter = DcsoBloomFilter::from_reader(&mut reader)?;
            Ok(Self::Dcso(filter))
        }
    }

    fn contains(&self, normalized_lower: &str) -> bool {
        match self {
            Self::FastBloom(bf) => bf.contains(normalized_lower),
            // CIRCL Hashlookup stores uppercase SHA-1 hashes; check both cases for compatibility
            Self::Dcso(bf) => {
                bf.contains_bytes(normalized_lower.as_bytes())
                    || bf.contains_bytes(normalized_lower.to_uppercase().as_bytes())
            }
        }
    }
}

struct AppState {
    filters: HashMap<String, UnifiedBloomFilter>,
}

fn load_bloom_filters(dir_path: &str) -> HashMap<String, UnifiedBloomFilter> {
    let mut filters = HashMap::new();
    let path = Path::new(dir_path);

    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(e) => {
            eprintln!("Warning: Could not read directory '{}': {}", dir_path, e);
            return filters;
        }
    };

    for entry in entries.flatten() {
        let file_path = entry.path();
        if file_path.is_file() && file_path.extension().and_then(|s| s.to_str()) == Some("bloom") {
            let Some(filter_name) = file_path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };

            match UnifiedBloomFilter::from_path(&file_path) {
                Ok(filter) => {
                    let format_label = match filter {
                        UnifiedBloomFilter::FastBloom(_) => "fastbloom JSON",
                        UnifiedBloomFilter::Dcso(_) => "DCSO/Poppy binary",
                    };
                    println!(
                        "Loaded Bloom filter '{}' ({}) from {:?}",
                        filter_name, format_label, file_path
                    );
                    filters.insert(filter_name.to_string(), filter);
                }
                Err(e) => eprintln!("Failed to load {:?}: {}", file_path, e),
            }
        }
    }

    filters
}

fn build_bloom_from_txt(
    txt_path: &str,
    out_path: &str,
    fp_rate: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    let file = File::open(txt_path)?;
    let reader = BufReader::new(file);

    let items: Vec<String> = reader
        .lines()
        .map_while(Result::ok)
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .collect();

    println!(
        "Building Bloom filter for {} items (FP rate: {})...",
        items.len(),
        fp_rate
    );

    let mut filter = FastBloomFilter::with_false_pos(fp_rate).expected_items(items.len());
    for item in &items {
        filter.insert(item);
    }

    let out_file = File::create(out_path)?;
    let writer = BufWriter::new(out_file);
    serde_json::to_writer(writer, &filter)?;
    println!("Saved filter to {}", out_path);
    Ok(())
}

async fn check_observables(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CheckRequest>,
) -> Json<Vec<BloomHit>> {
    let mut results = Vec::new();

    for obs in payload.values {
        let normalized = obs.trim().to_lowercase();
        let mut matched_filters = Vec::new();

        for (name, filter) in &state.filters {
            if filter.contains(&normalized) {
                matched_filters.push(name.clone());
            }
        }

        if !matched_filters.is_empty() {
            results.push(BloomHit {
                value: obs,
                hits: matched_filters,
            });
        }
    }

    Json(results)
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--build") {
        let input = args
            .get(2)
            .expect("Usage: bloomcheck --build <input.txt> <output.bloom>");
        let output = args
            .get(3)
            .expect("Usage: bloomcheck --build <input.txt> <output.bloom>");
        build_bloom_from_txt(input, output, 0.001).expect("Failed to build bloom filter");
        return;
    }

    let bloom_dir = env::var("BLOOM_DIR")
        .or_else(|_| env::var("N8N_BLOOM_DIR"))
        .unwrap_or_else(|_| "/data".to_string());
    println!("Loading .bloom files from: {}", bloom_dir);

    let filters = load_bloom_filters(&bloom_dir);
    println!("Total filters loaded: {}", filters.len());

    let state = Arc::new(AppState { filters });

    let app = Router::new()
        .route("/check", post(check_observables))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8100").await.unwrap();
    println!("Listening on 0.0.0.0:8100");
    axum::serve(listener, app).await.unwrap();
}
