#[derive(Debug, Serialize, Deserialize)]
struct ProtocolFile {
  pub version: String,
  pub template: Option<String>,
  pub variable: HashMap<String, std::rc::Rc<Variable>>,
  pub hooks: Vec<Hook>,
  pub decoding: HashMap<String, std::rc::Rc<DecodingSchema>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Hook {
  expression: String,
  location: String,
  decoding: Decoding,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum Decoding {
  Name(String),
  Inline(DecodingSchema),
}

#[derive(Debug, Serialize, Deserialize)]
enum DecodingSchema {
  Group(Group),
  Variable(Variable),
  Switch(Switch),
  ElseIf(ElseIf),
  Hook(Hook),
}

enum Loop {
  do_while(String),
  for_loop(String),
}

struct Group {
  pub name: String,
  pub short_name: String,
  pub long_name: String,
  pub tag: String,
  pub fields: DecodingSchema,
  pub enable: Option<String>,
  pub recursion: Option<Loop>,
}

struct Variable {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub extend: Option<String>,
  pub format: Option<String>,
  pub length: String,
  pub states: Option<Vec<States>>,
  pub enable: Option<String>,
  pub summary: Option<bool>,
  pub endian: Option<String>,
}

struct Hook {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub length: String,
  pub enable: Option<String>,
}

struct States {
  pub name: String,
  pub description: Option<String>,
  pub value: Option<u64>,
  pub start: Option<u64>,
  pub end: Option<u64>,
}

struct Switch {
  pub cases: HashMap<String, DecodingSchema>,
}

struct ElseIf {
  pub expression: HashMap<String, DecodingSchema>,
}
