use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_path(name: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock before unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "anise_cli_crc32_{}_{}_{}",
        std::process::id(),
        nonce,
        name
    ))
}

#[test]
fn convert_tpc_and_fk_print_filesystem_crc32() {
    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");

    // 1. convert-tpc
    let pca_out = temp_path("pck11_iers.pca");
    let output = Command::new(env!("CARGO_BIN_EXE_anise-cli"))
        .args([
            "convert-tpc",
            data_dir.join("pck00011.tpc").to_str().unwrap(),
            data_dir.join("gm_de440.tpc").to_str().unwrap(),
            pca_out.to_str().unwrap(),
            "--use-iers-earth-gm",
        ])
        .output()
        .expect("failed to run anise-cli convert-tpc");

    assert!(
        output.status.success(),
        "convert-tpc failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let pca_bytes = std::fs::read(&pca_out).expect("failed to read generated pca");
    let expected_pca_crc32 = crc32fast::hash(&pca_bytes);
    let pca_stdout = String::from_utf8_lossy(&output.stdout);
    let expected_pca_line = format!("CRC32 = 0x{expected_pca_crc32:08x} ({expected_pca_crc32})");
    assert!(
        pca_stdout.contains(&expected_pca_line),
        "expected `{expected_pca_line}` in stdout, got:\n{pca_stdout}"
    );

    // Verify `anise-cli check` accepts the filesystem CRC32 and rejects a mismatched CRC32
    let check_ok = Command::new(env!("CARGO_BIN_EXE_anise-cli"))
        .args([
            "check",
            pca_out.to_str().unwrap(),
            &expected_pca_crc32.to_string(),
        ])
        .output()
        .expect("failed to run anise-cli check");
    assert!(
        check_ok.status.success(),
        "check failed for valid filesystem CRC32: {}",
        String::from_utf8_lossy(&check_ok.stderr)
    );

    let check_bad = Command::new(env!("CARGO_BIN_EXE_anise-cli"))
        .args([
            "check",
            pca_out.to_str().unwrap(),
            &(expected_pca_crc32 ^ 1).to_string(),
        ])
        .output()
        .expect("failed to run anise-cli check");
    assert!(
        !check_bad.status.success(),
        "check should fail for mismatched filesystem CRC32"
    );
    let _ = std::fs::remove_file(&pca_out);

    // 2. convert-fk
    let epa_out = temp_path("moon_fk.epa");
    let output = Command::new(env!("CARGO_BIN_EXE_anise-cli"))
        .args([
            "convert-fk",
            data_dir.join("moon_de440_250416.tf").to_str().unwrap(),
            epa_out.to_str().unwrap(),
        ])
        .output()
        .expect("failed to run anise-cli convert-fk");

    assert!(
        output.status.success(),
        "convert-fk failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let epa_bytes = std::fs::read(&epa_out).expect("failed to read generated epa");
    let expected_epa_crc32 = crc32fast::hash(&epa_bytes);
    let epa_stdout = String::from_utf8_lossy(&output.stdout);
    let expected_epa_line = format!("CRC32 = 0x{expected_epa_crc32:08x} ({expected_epa_crc32})");
    assert!(
        epa_stdout.contains(&expected_epa_line),
        "expected `{expected_epa_line}` in stdout, got:\n{epa_stdout}"
    );
    let _ = std::fs::remove_file(&epa_out);
}
