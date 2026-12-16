/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

#![cfg(test)]

use super::*;

#[test]
fn wire_headers_preserve_utf8_and_repeated_values_but_drop_controls() {
    let wire = HashMap::from([(
        "x-display-name".to_owned(),
        vec![
            "Jos\u{e9}".to_owned(),
            "second".to_owned(),
            "bad\r\nvalue".to_owned(),
        ],
    )]);
    let headers = headers_from_wire(&wire);
    assert_eq!(
        headers
            .get_all("x-display-name")
            .iter()
            .map(HeaderValue::as_bytes)
            .collect::<Vec<_>>(),
        vec!["Jos\u{e9}".as_bytes(), b"second".as_slice()]
    );
}
