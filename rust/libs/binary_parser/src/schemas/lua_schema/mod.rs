struct LuaSchema {
  pub schema: Schema,
}

impl LuaSchema {
  pub fn new() -> Self {
    Self {
      schema: Schema::new(),
    }
  }
}
