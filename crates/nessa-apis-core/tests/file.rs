use nessa_apis_core::{requests, Name, RequestText, TooLarge};

fn read(text: &str) -> Vec<RequestText> {
    let read = requests(text);
    read.iter().map(|one| one.text().unwrap()).collect()
}

fn only(text: &str) -> RequestText {
    let mut all = read(text);
    assert_eq!(all.len(), 1, "{all:?}");
    all.remove(0)
}

fn request(method: &str, address: &str, headers: &str, body: &str) -> RequestText {
    RequestText {
        method: method.into(),
        address: address.into(),
        headers: headers.into(),
        body: body.into(),
        body_file: None,
    }
}

#[test]
fn spec_apitest_001_requests_of_a_file() {
    let file = "\u{feff}GET http://localhost/a HTTP/1.1\r\n\r\n###\r\n\r\n####\r\npost http://localhost/b\r\nX-A: 1\r\n\r\n{\r\n\r\n  \"a\": 1\r\n}\r\n\r\n\r\n###\r\n";
    assert_eq!(
        read(file),
        [
            request("GET", "http://localhost/a", "", ""),
            request("POST", "http://localhost/b", "X-A: 1", "{\n\n  \"a\": 1\n}"),
        ]
    );
    assert!(read("").is_empty());
}

#[test]
fn spec_apitest_001_names() {
    let file = "### All users\nGET /a\n###\n# @name one-user\nGET /b\n### Title\n// @name = named\nGET /c\n###\nGET /d?x={{y}}\n";
    let found = requests(file);
    let names: Vec<_> = found.iter().map(|one| one.name.clone()).collect();
    let given = |name: &str| Name::Given(name.into());
    let written = Name::Written {
        method: "GET".into(),
        address: "/d?x={{y}}".into(),
    };
    assert_eq!(
        names,
        [
            given("All users"),
            given("one-user"),
            given("named"),
            written
        ]
    );
}

#[test]
fn spec_apitest_001_method_left_out() {
    for line in [
        "http://localhost/a b",
        "localhost:3000/x",
        "{{host}}/x HTTP/1.1",
        "/x",
    ] {
        let address = line.trim_end_matches(" HTTP/1.1");
        assert_eq!(only(line), request("GET", address, "", ""));
    }
    assert!(read("import ./other\nrun #all").is_empty());
    assert_eq!(only("GRAPHQL http://x/").method, "GRAPHQL");
}

#[test]
fn spec_apitest_001_address_over_lines() {
    let file = "GET http://localhost\n  /users\n  /1\n  ?page=2\n&size=3 HTTP/1.1\nX-A: 1\n\n?no=1";
    let address = "http://localhost/users/1?page=2&size=3";
    assert_eq!(only(file), request("GET", address, "X-A: 1", "?no=1"));
}

#[test]
fn spec_apitest_001_path_and_host() {
    let text = only("@at = localhost:3000\nGET /x\nHost: {{at}}");
    assert_eq!(text.address, "http://localhost:3000/x");
    assert_eq!(only("GET /x\nHost:").address, "/x");
}

#[test]
fn spec_apitest_001_headers_and_comments() {
    let file = "# a comment\n// GET http://no\n\nGET http://localhost/\nAccept: */*\n# X-No: 1\n  X-Yes: a:b  \n// no\n\n# in the body\n// too";
    let headers = "Accept: */*\nX-Yes: a:b";
    let body = "# in the body\n// too";
    assert_eq!(
        only(file),
        request("GET", "http://localhost/", headers, body)
    );
}

#[test]
fn spec_apitest_001_body_from_a_file() {
    for (line, file) in [
        ("< ./a b.json", "./a b.json"),
        ("<@ ./a.json", "./a.json"),
        ("<@latin1 {{dir}}/a.json", "data/a.json"),
        ("--part\n\n< ./1.png\n--part--", "./1.png"),
    ] {
        let text = only(&format!("@dir=data\nPOST /x\n\n{line}"));
        assert_eq!(text.body_file.as_deref(), Some(file));
        assert_eq!(text.body, "");
    }
    let xml = only("POST /x\n\n<a>\n  <b/>\n</a>");
    assert_eq!(xml.body, "<a>\n  <b/>\n</a>");
    assert_eq!(xml.body_file, None);
}

#[test]
fn spec_apitest_001_scripts_left_out() {
    let file = "< {%\n  GET http://no\n%}\nPOST /x\n\n{}\n\n> {%\n client.log(1)\n%}\n###\n< {% a %}\nGET /y\n\n> ./check.js\n###\nGET /z\n\n<> ./old.json\n";
    assert_eq!(
        read(file),
        [
            request("POST", "/x", "", "{}"),
            request("GET", "/y", "", ""),
            request("GET", "/z", "", "")
        ]
    );
}

#[test]
fn spec_apitest_001_file_values() {
    let file = "GET {{host}}/{{ id }}?q={{unknown}}\nX: {{$guid}}\n\n{{word}} {{a\n###\n@host = http://localhost:{{port}}\n@port=3000\n@id = 1\n###\n@id = 2\n@word = a\\nb\\\\c\n@bad name = 3";
    let expected = request(
        "GET",
        "http://localhost:3000/2?q={{unknown}}",
        "X: {{$guid}}",
        "a\nb\\c {{a",
    );
    assert_eq!(only(file), expected);
}

#[test]
fn spec_apitest_001_value_in_a_circle() {
    let text = only("@a = {{b}}\n@b = <{{a}}>\nGET http://x/{{a}}{{b}}");
    assert_eq!(text.address, "http://x/<{{a}}><{{b}}>");
}

#[test]
fn spec_apitest_001_value_that_explodes() {
    for last in ["xx", ""] {
        let mut file = format!("@v0 = {last}\n");
        for at in 1..40 {
            let before = at - 1;
            file.push_str(&format!("@v{at} = {{{{v{before}}}}}{{{{v{before}}}}}\n"));
        }
        file.push_str("GET /{{v31}}\n###\nGET /{{v1}}");
        let found = requests(&file);
        assert_eq!(found[0].text(), Err(TooLarge));
        assert_eq!(
            found[1].text().unwrap().address,
            format!("/{}", last.repeat(2))
        );
    }
    let deep: String = (0..100_000)
        .map(|at| format!("@v{at} = {{{{v{}}}}}\n", at + 1))
        .collect();
    let deep = format!("{deep}GET /{{{{v0}}}}");
    assert_eq!(only(&deep).address, "/{{v32}}");
}

#[test]
fn spec_apitest_001_any_text() {
    let parts = [
        "###",
        "\n",
        "\r\n",
        "GET ",
        "/x",
        " HTTP/1.1",
        "@a=",
        "{{",
        "a",
        "}}",
        "< {%",
        "%}",
        "> {%",
        "< ./f",
        "# @name",
        "//",
        "?",
        "ü",
        "\u{0}",
        ":",
        "\\",
        " ",
    ];
    let mut seed = 7_u64;
    for _ in 0..20_000 {
        let mut text = String::new();
        for _ in 0..12 {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            text.push_str(parts[(seed >> 33) as usize % parts.len()]);
        }
        for one in requests(&text) {
            let read = one.text().unwrap();
            assert!(
                !read.method.is_empty() && !read.address.is_empty(),
                "{text:?}"
            );
        }
    }
}
