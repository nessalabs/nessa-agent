use regex::Regex;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const ROUTER: &str = include_str!("../../../../protocol/router/v1.json");
const DEFINITIONS: &str = "#/$defs/";
const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

pub struct Schema {
    definitions: BTreeMap<String, Node>,
}

struct Node(Vec<Rule>);

enum Kind {
    Object,
    Array,
    String,
    Boolean,
    Null,
    Integer,
}

enum Rule {
    Definition(String),
    OneOf(Vec<Node>),
    Type(Kind),
    Const(Value),
    Enum(Vec<Value>),
    Pattern(Regex),
    MinLength(u64),
    MaxLength(u64),
    Minimum(f64),
    Maximum(f64),
    MinItems(u64),
    MaxItems(u64),
    Items(Node),
    Required(Vec<String>),
    Properties(BTreeMap<String, Node>),
    Closed(Vec<String>),
}

pub fn router() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| Schema::read(ROUTER).expect("protocol/router/v1.json is a schema"))
}

pub fn parse(text: &str) -> Result<Value, String> {
    serde_json::from_str::<Plain>(text)
        .map(|plain| plain.0)
        .map_err(|error| error.to_string())
}

struct Plain(Value);

impl<'de> Deserialize<'de> for Plain {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(PlainVisitor)
    }
}

struct PlainVisitor;

impl<'de> Visitor<'de> for PlainVisitor {
    type Value = Plain;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Plain, E> {
        Ok(Plain(Value::Bool(value)))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Plain, E> {
        Ok(Plain(Value::from(value)))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Plain, E> {
        Ok(Plain(Value::from(value)))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Plain, E> {
        Number::from_f64(value)
            .map(|number| Plain(Value::Number(number)))
            .ok_or_else(|| E::custom("a number is finite"))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Plain, E> {
        Ok(Plain(Value::from(value)))
    }

    fn visit_unit<E: Error>(self) -> Result<Plain, E> {
        Ok(Plain(Value::Null))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Plain, A::Error> {
        let mut read = Vec::new();
        while let Some(Plain(item)) = items.next_element()? {
            read.push(item);
        }
        Ok(Plain(Value::Array(read)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Plain, A::Error> {
        let mut read = Map::new();
        while let Some((name, Plain(field))) = fields.next_entry::<String, Plain>()? {
            if read.contains_key(&name) {
                return Err(A::Error::custom(format!("{name} is given twice")));
            }
            read.insert(name, field);
        }
        Ok(Plain(Value::Object(read)))
    }
}

fn same_in_both_dialects(pattern: &str) -> bool {
    let mut class = false;
    let mut escaped = false;
    let mut before = None;
    for (index, symbol) in pattern.char_indices() {
        let last = index + symbol.len_utf8() == pattern.len();
        let fine = match symbol {
            _ if escaped => !symbol.is_alphanumeric(),
            '.' => class,
            '[' => !class,
            '?' => before != Some('('),
            '^' => index == 0 || (class && before == Some('[')),
            '$' => last,
            _ => symbol.is_ascii(),
        };
        if !fine {
            return false;
        }
        match symbol {
            _ if escaped => {}
            '[' => class = true,
            ']' => class = false,
            _ => {}
        }
        escaped = !escaped && symbol == '\\';
        before = Some(symbol);
    }
    !escaped && !class
}

fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| same(left, right))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(name, left)| right.get(name).is_some_and(|right| same(left, right)))
        }
        _ => left == right,
    }
}

fn count(rule: &str, argument: &Value) -> Result<u64, String> {
    argument
        .as_u64()
        .ok_or_else(|| format!("{rule} takes a count"))
}

fn number(rule: &str, argument: &Value) -> Result<f64, String> {
    argument
        .as_f64()
        .ok_or_else(|| format!("{rule} takes a number"))
}

fn names(rule: &str, argument: &Value) -> Result<Vec<String>, String> {
    let Value::Array(names) = argument else {
        return Err(format!("{rule} takes a list of names"));
    };
    names
        .iter()
        .map(|name| name.as_str().map(str::to_owned))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("{rule} takes a list of names"))
}

fn nodes(rule: &str, argument: &Value) -> Result<BTreeMap<String, Node>, String> {
    let Value::Object(nodes) = argument else {
        return Err(format!("{rule} takes named schemas"));
    };
    nodes
        .iter()
        .map(|(name, node)| Ok((name.clone(), Node::read(node)?)))
        .collect()
}

impl Node {
    fn read(node: &Value) -> Result<Self, String> {
        let Value::Object(rules) = node else {
            return Err("a schema is an object".into());
        };
        let mut read = Vec::new();
        for (rule, argument) in rules {
            read.extend(Self::rule(rule, argument, rules)?);
        }
        Ok(Self(read))
    }

    fn rule(
        rule: &str,
        argument: &Value,
        rules: &Map<String, Value>,
    ) -> Result<Option<Rule>, String> {
        Ok(Some(match (rule, argument) {
            ("description", Value::String(_)) => return Ok(None),
            ("$ref", Value::String(path)) => match path.strip_prefix(DEFINITIONS) {
                Some(name) if !name.contains(['/', '~', '%']) => Rule::Definition(name.to_owned()),
                _ => return Err(format!("$ref names a definition: {path}")),
            },
            ("oneOf", Value::Array(options)) => {
                Rule::OneOf(options.iter().map(Node::read).collect::<Result<_, _>>()?)
            }
            ("type", Value::String(name)) => Rule::Type(match name.as_str() {
                "object" => Kind::Object,
                "array" => Kind::Array,
                "string" => Kind::String,
                "boolean" => Kind::Boolean,
                "null" => Kind::Null,
                "integer" => Kind::Integer,
                other => return Err(format!("no type {other}")),
            }),
            ("const", constant) => Rule::Const(constant.clone()),
            ("enum", Value::Array(allowed)) => Rule::Enum(allowed.clone()),
            ("pattern", Value::String(pattern)) if same_in_both_dialects(pattern) => {
                Rule::Pattern(Regex::new(pattern).map_err(|error| error.to_string())?)
            }
            ("minLength", limit) => Rule::MinLength(count(rule, limit)?),
            ("maxLength", limit) => Rule::MaxLength(count(rule, limit)?),
            ("minimum", limit) => Rule::Minimum(number(rule, limit)?),
            ("maximum", limit) => Rule::Maximum(number(rule, limit)?),
            ("minItems", limit) => Rule::MinItems(count(rule, limit)?),
            ("maxItems", limit) => Rule::MaxItems(count(rule, limit)?),
            ("items", each) => Rule::Items(Node::read(each)?),
            ("required", required) => Rule::Required(names(rule, required)?),
            ("properties", properties) => Rule::Properties(nodes(rule, properties)?),
            ("additionalProperties", Value::Bool(false)) => {
                Rule::Closed(match rules.get("properties") {
                    Some(Value::Object(properties)) => properties.keys().cloned().collect(),
                    Some(_) => return Err("properties takes named schemas".into()),
                    None => Vec::new(),
                })
            }
            _ => return Err(format!("this reader does not know {rule}: {argument}")),
        }))
    }

    fn definitions<'a>(&'a self, out: &mut Vec<&'a str>) {
        for rule in &self.0 {
            match rule {
                Rule::Definition(name) => out.push(name),
                Rule::OneOf(options) => options.iter().for_each(|node| node.definitions(out)),
                Rule::Items(each) => each.definitions(out),
                Rule::Properties(properties) => {
                    properties.values().for_each(|node| node.definitions(out))
                }
                _ => {}
            }
        }
    }
}

impl Schema {
    pub fn read(text: &str) -> Result<Self, String> {
        let Value::Object(root) = parse(text)? else {
            return Err("a schema is an object".into());
        };
        let mut definitions = None;
        for (name, argument) in &root {
            match (name.as_str(), argument) {
                ("$schema", Value::String(dialect)) if dialect == DIALECT => {}
                ("$id" | "title" | "$comment", Value::String(_)) => {}
                ("$defs", defined) => definitions = Some(nodes(name, defined)?),
                _ => return Err(format!("this reader does not know {name}: {argument}")),
            }
        }
        let definitions = definitions.ok_or("a schema has $defs")?;
        let mut named = Vec::new();
        definitions
            .values()
            .for_each(|node| node.definitions(&mut named));
        if let Some(missing) = named.iter().find(|name| !definitions.contains_key(**name)) {
            return Err(format!("no definition {missing}"));
        }
        let mut reach: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (name, node) in &definitions {
            node.definitions(reach.entry(name).or_default());
        }
        for start in definitions.keys() {
            let mut seen = Vec::new();
            let mut next = reach[start.as_str()].clone();
            while let Some(name) = next.pop() {
                if name == start {
                    return Err(format!("{start} names itself"));
                }
                if !seen.contains(&name) {
                    seen.push(name);
                    next.extend(&reach[name]);
                }
            }
        }
        Ok(Self { definitions })
    }

    pub fn accepts(&self, definition: &str, value: &Value) -> Result<(), String> {
        match self.definitions.get(definition) {
            Some(node) if self.fits(node, value) => Ok(()),
            Some(_) => Err(format!("not a {definition}")),
            None => Err(format!("no definition {definition}")),
        }
    }

    fn fits(&self, node: &Node, value: &Value) -> bool {
        node.0.iter().all(|rule| self.holds(rule, value))
    }

    fn holds(&self, rule: &Rule, value: &Value) -> bool {
        match (rule, value) {
            (Rule::Definition(name), _) => self
                .definitions
                .get(name)
                .is_some_and(|node| self.fits(node, value)),
            (Rule::OneOf(options), _) => {
                options
                    .iter()
                    .filter(|option| self.fits(option, value))
                    .count()
                    == 1
            }
            (Rule::Type(kind), _) => match kind {
                Kind::Object => value.is_object(),
                Kind::Array => value.is_array(),
                Kind::String => value.is_string(),
                Kind::Boolean => value.is_boolean(),
                Kind::Null => value.is_null(),
                Kind::Integer => value.as_f64().is_some_and(|number| number.fract() == 0.0),
            },
            (Rule::Const(constant), _) => same(constant, value),
            (Rule::Enum(allowed), _) => allowed.iter().any(|allowed| same(allowed, value)),
            (Rule::Pattern(pattern), Value::String(text)) => pattern.is_match(text),
            (Rule::MinLength(limit), Value::String(text)) => text.chars().count() as u64 >= *limit,
            (Rule::MaxLength(limit), Value::String(text)) => text.chars().count() as u64 <= *limit,
            (Rule::Minimum(limit), Value::Number(number)) => {
                number.as_f64().is_some_and(|number| number >= *limit)
            }
            (Rule::Maximum(limit), Value::Number(number)) => {
                number.as_f64().is_some_and(|number| number <= *limit)
            }
            (Rule::MinItems(limit), Value::Array(items)) => items.len() as u64 >= *limit,
            (Rule::MaxItems(limit), Value::Array(items)) => items.len() as u64 <= *limit,
            (Rule::Items(each), Value::Array(items)) => {
                items.iter().all(|item| self.fits(each, item))
            }
            (Rule::Required(names), Value::Object(fields)) => {
                names.iter().all(|name| fields.contains_key(name))
            }
            (Rule::Properties(properties), Value::Object(fields)) => fields
                .iter()
                .filter_map(|(name, field)| Some((properties.get(name)?, field)))
                .all(|(property, field)| self.fits(property, field)),
            (Rule::Closed(known), Value::Object(fields)) => {
                fields.keys().all(|name| known.contains(name))
            }
            (
                Rule::Pattern(_)
                | Rule::MinLength(_)
                | Rule::MaxLength(_)
                | Rule::Minimum(_)
                | Rule::Maximum(_)
                | Rule::MinItems(_)
                | Rule::MaxItems(_)
                | Rule::Items(_)
                | Rule::Required(_)
                | Rule::Properties(_)
                | Rule::Closed(_),
                _,
            ) => true,
        }
    }
}
