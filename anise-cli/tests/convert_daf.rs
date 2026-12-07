/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use std::{fs, path::PathBuf, process::Command};

#[test]
fn converts_both_ways_and_refuses_invalid_input_or_overwrites() {
    let root = std::env::temp_dir().join(format!("anise-daf-cli-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let data = std::env::var_os("ANISE_DAF_TEST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data"));
    let original = fs::read(data.join("gmat-hermite.bsp")).unwrap();
    assert_eq!(&original[88..96], b"LTL-IEEE", "fetch Git LFS fixtures");
    let input = root.join("input.bsp");
    let big = root.join("big.bsp");
    let roundtrip = root.join("roundtrip.bsp");
    fs::write(&input, &original).unwrap();
    let convert = |source: &PathBuf, target: &PathBuf, order: &str| {
        Command::new(env!("CARGO_BIN_EXE_anise-cli"))
            .args(["convert-daf"])
            .arg(source)
            .arg(target)
            .arg(order)
            .output()
            .unwrap()
    };
    let result = convert(&input, &big, "big");
    assert!(result.status.success(), "{:?}", result);
    assert_eq!(&fs::read(&big).unwrap()[88..96], b"BIG-IEEE");
    assert!(convert(&big, &roundtrip, "little").status.success());
    assert_eq!(fs::read(&roundtrip).unwrap(), original);
    assert!(!convert(&input, &input, "big").status.success());
    assert!(!convert(&input, &roundtrip, "big").status.success());
    assert_eq!(fs::read(&input).unwrap(), original);
    assert_eq!(fs::read(&roundtrip).unwrap(), original);
    let invalid = root.join("invalid.bsp");
    let absent = root.join("absent.bsp");
    fs::write(&invalid, b"invalid DAF").unwrap();
    assert!(!convert(&invalid, &absent, "big").status.success());
    assert!(!absent.exists());
    fs::remove_dir_all(root).unwrap();
}
