//! Tests del filtro de GraphQL (0012): solo `query` o `{` al inicio de cada
//! definición, y un cuerpo JSON con `query` y `variables`.

use super::{is_read_only, is_read_only_body};
use crate::test_support::sample;

// El documento

#[test]
fn queries_pass() {
    for document in [
        "query { viewer { login } }",
        "{ viewer { login } }",
        "query Issues($owner: String!, $repo: String!, $after: String) {\n  repository(owner: $owner, name: $repo) {\n    issues(first: 100, after: $after) { nodes { number } }\n  }\n}\n",
        "query A { a } query B { b }",
        "query A { a }\n{ b }",
        "query\t{ a, b }\r\n",
        "query Q($x: In = {a: 1}) { a(x: $x) }",
        "query Q @dir(if: true) { a @include(if: $x) }",
        "query mutation { a }",
        "query { a(x: [1, 2]) }",
    ] {
        assert!(is_read_only(document), "{document:?}");
    }
}

#[test]
fn strings_and_comments_do_not_count() {
    for document in [
        "query { search(query: \"<mutation> { x }\") { a } }",
        "query { a(x: \"} # {\") }",
        "query { a(x: \"\\\" } mutation {\") }",
        "query { a(x: \"\\\\\") }",
        "query { a(x: \"\") }",
        "query { a(x: \"\"\" } mutation { \"\"\") }",
        "query { a(x: \"\"\" \\\"\"\" } mutation { \"\"\") }",
        "query { a(x: \"\"\"\nvarias\nlineas\n\"\"\") }",
        "# mutation { x }\nquery { a }",
        "# c\rquery { a }",
        "query { a } # mutation { b }",
    ] {
        let document = sample(document);
        assert!(is_read_only(&document), "{document:?}");
    }
}

#[test]
fn mutation_and_subscription_are_rejected() {
    for document in [
        "<mutation> { a }",
        "subscription { a }",
        "<mutation> M { a }",
        "query { a } mutation { b }",
        "query { a }\nmutation { b }",
        "{ a } subscription { b }",
        "  \n\t mutation { a }",
        ",mutation { a }",
        "# x\nmutation { a }",
        "query { a } # x\nmutation { b }",
        "query { a } # x\rmutation { b }",
        "query { a(x: \"y\") } mutation { b }",
        "query { a(x: \"\"\"y\"\"\") } mutation { b }",
    ] {
        let document = sample(document);
        assert!(!is_read_only(&document), "{document:?}");
    }
}

#[test]
fn other_first_words_are_rejected() {
    for document in [
        "Mutation { a }",
        "MUTATION { a }",
        "Query { a }",
        "QUERY { a }",
        "\"descripción\" query { a }",
        "\"\"\"descripción\"\"\" query { a }",
        "fragment F on Repository { name } query { a }",
        "schema { query: Q }",
        "type Q { a: Int }",
        "extend type Q { b: Int }",
        "123 { a }",
        "{ a } 123mutation { b }",
        "...mutation { a }",
        "$mutation { a }",
        "@mutation { a }",
        "query { a } ( mutation { b } )",
    ] {
        assert!(!is_read_only(document), "{document:?}");
    }
}

#[test]
fn non_ascii_and_control_bytes_are_rejected() {
    for document in [
        "\u{feff}query { a }",
        "query { a }\u{a0}mutation { b }",
        "query { a }\u{2028}mutation { b }",
        "query { a }\u{85}mutation { b }",
        "query { a(x: \"á\") }",
        "query { a }\u{0}mutation { b }",
        "query { a }\u{b}mutation { b }",
        "query { a }\u{c}mutation { b }",
        "query { a }\u{7f}",
    ] {
        assert!(!is_read_only(document), "{document:?}");
    }
}

#[test]
fn malformed_documents_are_rejected() {
    for document in [
        "",
        "   ",
        "# solo un comentario",
        "query",
        "query Q($x: Int)",
        "query { a",
        "query { a }}",
        "query { a } }",
        "query { a } )",
        "query )( { a }",
        "{ a } query",
        "query { a(x: \"abc) }",
        "query { a(x: \"a\nb\") }",
        "query { a(x: \"a\rb\") }",
        "query { a(x: \"\"\"abc) }",
        "query { a(x: \"abc\\",
        // Un escape inválido: el string no cruza líneas ni acepta otra letra.
        "query { a(x: \"\\\n\") }",
        "query { a(x: \"\\\r\") }",
        "query { a(x: \"\\\r\n\") } mutation { b }",
        "query { a(x: \"\\q\") }",
        "query { a(x: \"\\U0041\") }",
        "query { a(x: \"\\ \") }",
        "query { a(x: \"<u>12\") }",
        "query { a(x: \"<u>12G4\") }",
        "query { a(x: \"<u>{41}\") }",
        "query { a(x: \"<u>",
    ] {
        let document = sample(document);
        assert!(!is_read_only(&document), "{document:?}");
    }
}

#[test]
fn valid_escapes_pass() {
    for escape in [
        "\\\"", "\\\\", "\\/", "\\b", "\\f", "\\n", "\\r", "\\t", "<u>0041", "<u>aF09",
    ] {
        let document = sample(&format!("query {{ a(x: \"x{escape}y\") }}"));
        assert!(is_read_only(&document), "{document:?}");
    }
}

// El cuerpo JSON

#[test]
fn body_with_a_query_passes() {
    for body in [
        r#"{"query":"query { a }"}"#,
        r#"{"query":"query {\n  a\n}\n"}"#,
        r#" { "query" : "{ a }" , "variables" : { "owner" : "ana-demo", "after" : null } } "#,
        r#"{"variables":{"x":"<mutation> { a }"},"query":"query { a(x: $x) }"}"#,
        r#"{"query":"query { a }","variables":null}"#,
        r#"{"query":"<u>0071uery { a }"}"#,
    ] {
        let body = sample(body);
        assert!(is_read_only_body(body.as_bytes()), "{body}");
    }
}

#[test]
fn json_escapes_are_decoded_before_checking() {
    for body in [
        r#"{"query":"<u>006dutation { a }"}"#,
        r#"{"query":"query { a }\nmutation { b }"}"#,
        r#"{"query":"query { a } <u>0023 x\nmutation { b }"}"#,
        r#"{"query":"query { a }<u>2028mutation { b }"}"#,
        r#"{"query":"<u>0071uery { a } <u>006dutation { b }"}"#,
    ] {
        let body = sample(body);
        assert!(body.contains('\\'), "sin escape: {body}");
        assert!(!is_read_only_body(body.as_bytes()), "{body}");
    }
}

#[test]
fn body_that_is_not_a_single_query_is_rejected() {
    for body in [
        r#"{"query":"<mutation> { a }"}"#,
        r#"{"query":"query { a }","query":"<mutation> { b }"}"#,
        // La repetición se rechaza sola, gane la primera o la última.
        r#"{"query":"<mutation> { b }","query":"query { a }"}"#,
        r#"{"query":"query { a }","query":"query { b }"}"#,
        r#"{"query":"query { a }","variables":{},"variables":{}}"#,
        r#"{"query":"query { a }","operationName":"A"}"#,
        r#"{"query":"query { a }","extensions":{}}"#,
        r#"{"Query":"query { a }"}"#,
        r#"[{"query":"query { a }"}]"#,
        r#"{}"#,
        r#"{"variables":{}}"#,
        r#"{"query":1}"#,
        r#"{"query":null}"#,
        r#"{"query":"query { a }"} x"#,
        "no es json",
        "",
    ] {
        let body = sample(body);
        assert!(!is_read_only_body(body.as_bytes()), "{body}");
    }
}

#[test]
fn invalid_utf8_body_is_rejected() {
    assert!(!is_read_only_body(b"{\"query\":\"query { a }\xff\"}"));
}
