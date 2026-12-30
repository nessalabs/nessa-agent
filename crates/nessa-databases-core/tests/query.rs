use nessa_databases_core::{typed, Compare, Filter, Kind, Named, Order, TableQuery};

#[derive(Debug, PartialEq)]
enum Piece {
    Name(String),
    Value(String),
    Rest(String),
}

fn pieces(sql: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = sql.chars().peekable();
    while let Some(first) = rest.next() {
        if first != '\'' && first != '"' {
            match out.last_mut() {
                Some(Piece::Rest(text)) => text.push(first),
                _ => out.push(Piece::Rest(first.into())),
            }
            continue;
        }
        let mut text = String::new();
        loop {
            match rest.next() {
                Some(letter) if letter == first => match rest.next_if_eq(&first) {
                    Some(again) => text.push(again),
                    None => break,
                },
                Some(letter) => text.push(letter),
                None => panic!("left open: {sql}"),
            }
        }
        out.push(match first {
            '\'' => Piece::Value(text),
            _ => Piece::Name(text),
        });
    }
    out
}

fn words() -> Vec<String> {
    let letters = ['\'', '"', '\\', ';', '-', ')', 'a', '\n', 'é'];
    let mut all = vec![String::new()];
    let mut last = all.clone();
    for _ in 0..3 {
        last = last
            .iter()
            .flat_map(|word| letters.iter().map(move |letter| format!("{word}{letter}")))
            .collect();
        all.extend(last.clone());
    }
    all
}

fn named(name: &str, kind: Option<&str>) -> Named {
    Named {
        name: name.into(),
        kind: kind.map(String::from),
    }
}

fn asked(name: &str, value: &str) -> TableQuery {
    let filter = |compare| Filter {
        column: name.into(),
        compare,
    };
    TableQuery {
        schema: Some(name.into()),
        table: name.into(),
        columns: vec![named(name, None)],
        key: vec!["id".into()],
        filters: vec![
            filter(Compare::Is(value.into())),
            filter(Compare::IsNot(value.into())),
            filter(Compare::Contains(value.into())),
            filter(Compare::More(value.into())),
            filter(Compare::Less(value.into())),
            filter(Compare::Null),
            filter(Compare::NotNull),
        ],
        order: Some(Order {
            column: name.into(),
            down: true,
        }),
    }
}

fn shape(sql: &str, name: &str, value: &str) -> String {
    pieces(sql)
        .into_iter()
        .map(|piece| match piece {
            Piece::Name(one) if one == name => "<name>".into(),
            Piece::Value(one) if one == value => "<value>".into(),
            Piece::Name(one) => format!("\"{one}\""),
            Piece::Value(one) => format!("'{one}'"),
            Piece::Rest(rest) => rest,
        })
        .collect()
}

#[test]
fn prop_database_003_names_and_values_stay_in_their_quotes() {
    for kind in [Kind::Postgres, Kind::Sqlite] {
        let plain = asked("name", "value").written(kind, 0).expect("written");
        for word in words() {
            let odd = asked("name", &word).written(kind, 0).expect("written");
            for (odd, plain) in [(&odd.run, &plain.run), (&odd.shown, &plain.shown)] {
                assert_eq!(shape(odd, "name", &word), shape(plain, "name", "value"));
            }
            if word.is_empty() {
                assert_eq!(asked("", "value").written(kind, 0), None);
                continue;
            }
            let odd = asked(&word, "value").written(kind, 0).expect("written");
            for (odd, plain) in [(&odd.run, &plain.run), (&odd.shown, &plain.shown)] {
                assert_eq!(shape(odd, &word, "value"), shape(plain, "name", "value"));
            }
        }
        assert_eq!(asked("name", "a\0b").written(kind, 0), None);
        assert_eq!(asked("a\0b", "value").written(kind, 0), None);
    }
}

#[test]
fn a_table_is_asked_in_parts_that_fit_together() {
    let mut query = asked("name", "5");
    query.schema = None;
    query.filters = vec![Filter {
        column: "total".into(),
        compare: Compare::More("5".into()),
    }];
    let written = query.written(Kind::Postgres, 200).expect("written");
    assert_eq!(
        written.shown,
        "SELECT * FROM \"name\"\nWHERE \"total\" > '5'\nORDER BY \"name\" DESC"
    );
    assert_eq!(
        written.run,
        "SELECT left(CAST(t.\"name\" AS text), 2001) AS \"name\" FROM \"name\" AS t\n\
         WHERE t.\"total\" > '5'\nORDER BY t.\"name\" DESC, t.\"id\"\nLIMIT 201 OFFSET 200"
    );
    query.order = Some(Order {
        column: "id".into(),
        down: true,
    });
    let by_key = query.written(Kind::Sqlite, 0).expect("written").run;
    assert!(by_key.contains("ELSE t.\"total\" > CAST('5' AS NUMERIC) END"));
    query.columns.push(named("total", Some("integer")));
    let declared = query.written(Kind::Sqlite, 0).expect("written").shown;
    assert!(declared.contains("WHERE \"total\" > '5'\n"), "{declared}");
    assert!(by_key.contains("ORDER BY t.\"id\" DESC\n"), "{by_key}");
    assert!(query.goes_on());
    query.key.clear();
    assert!(!query.goes_on());
}

#[test]
fn typed_sql_loses_one_semicolon_and_keeps_its_comment() {
    let one = typed(Kind::Postgres, " select 1; ").expect("written");
    assert_eq!(one.shown, "select 1");
    assert_eq!(one.run, "SELECT * FROM (\nselect 1\n) AS r\nLIMIT 201");
    let said = typed(Kind::Postgres, "select 1 -- one").expect("written");
    assert!(said.run.contains("-- one\n)"));
    let two = typed(Kind::Sqlite, "select 1; select 2;").expect("written");
    assert_eq!(two.run, "select 1; select 2");
    for none in ["", " ; ", "a\0b", &"x".repeat(16 * 1024 + 1)] {
        assert_eq!(typed(Kind::Sqlite, none), None);
    }
}

#[test]
fn too_much_is_not_written() {
    let mut query = asked("name", "value");
    query.filters = vec![query.filters[0].clone(); 21];
    assert_eq!(query.written(Kind::Postgres, 0), None);
    query.filters.clear();
    query.columns.clear();
    assert_eq!(query.written(Kind::Postgres, 0), None);
}
