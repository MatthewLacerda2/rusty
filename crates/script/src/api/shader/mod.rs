mod blocks;
mod from_lua;

use mlua::{Lua, Value};

use super::{put, Reg};
use from_lua::parse_recipe;
use rusty_shadergen::assemble::assemble;
use rusty_shadergen::bake::base_source;
use rusty_shadergen::recipe::PassKind;
use rusty_shadergen::validate::validate_recipe;
use rusty_shadergen::{bake_recipe, engine_shader_dir, ShaderRecipe, DEFAULT_OUT_DIR};

pub fn register(lua: &Lua) -> Reg {
    let table = lua.create_table().map_err(|e| e.to_string())?;

    put(
        &table,
        "Bake",
        lua.create_function(|_, (recipe, out_dir): (Value, Option<String>)| {
            let recipe = parse_recipe(&recipe).map_err(mlua::Error::RuntimeError)?;
            bake(&recipe, out_dir)
        }),
    )?;

    put(
        &table,
        "Validate",
        lua.create_function(|lua, recipe: Value| {
            let recipe = parse_recipe(&recipe).map_err(mlua::Error::RuntimeError)?;
            let entries = dry_run(&recipe).map_err(mlua::Error::RuntimeError)?;
            lua.create_sequence_from(entries)
        }),
    )?;

    put(
        &table,
        "ToJson",
        lua.create_function(|_, recipe: Value| {
            let recipe = parse_recipe(&recipe).map_err(mlua::Error::RuntimeError)?;
            recipe.to_json().map_err(mlua::Error::RuntimeError)
        }),
    )?;

    put(
        &table,
        "Blocks",
        lua.create_function(|lua, pass: String| {
            let pass = parse_pass(&pass).map_err(mlua::Error::RuntimeError)?;
            blocks::blocks_table(lua, pass)
        }),
    )?;

    lua.globals()
        .set("Shader", table)
        .map_err(|e| e.to_string())
}

fn bake(recipe: &ShaderRecipe, out_dir: Option<String>) -> mlua::Result<String> {
    let out = out_dir.as_deref().unwrap_or(DEFAULT_OUT_DIR);
    bake_recipe(recipe, engine_shader_dir(), out)
        .map_err(|e| mlua::Error::RuntimeError(e.to_string()))
}

fn dry_run(recipe: &ShaderRecipe) -> Result<Vec<String>, String> {
    let base = base_source(recipe.pass, engine_shader_dir())?;
    let module = assemble(recipe, &base)?;
    validate_recipe(engine_shader_dir(), recipe, &module)
}

fn parse_pass(name: &str) -> Result<PassKind, String> {
    PassKind::parse(name).ok_or_else(|| {
        let lower = name.to_ascii_lowercase();
        format!("unknown shader pass: {lower} (want surface | postfx | ui)")
    })
}

#[cfg(test)]
mod tests {
    use mlua::Lua;

    use super::*;

    #[test]
    fn bake_writes_a_composing_postfx_module() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let dir = rusty_test_support::temp::dir().join("rusty_shader_api_bake");
        // Pass the path as a Lua global *value*, not interpolated into the Lua
        // source, so no character of it is read as Lua syntax.
        lua.globals().set("OUT", dir.to_str().unwrap()).unwrap();
        let script = r#"
            return Shader.Bake({
              pass = "postfx", name = "api_warm",
              blocks = { { id = "tint", params = { color = {1.0, 0.8, 0.6} } } }
            }, OUT)
        "#;
        let path: String = lua.load(script).eval().unwrap();
        assert!(path.ends_with("api_warm.wgsl"), "got {path}");
        let src = std::fs::read_to_string(&path).expect("baked file exists");
        assert!(src.contains("fn fs_main"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn validate_returns_entry_points_without_writing() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let entries: Vec<String> = lua
            .load(
                r#"return Shader.Validate({
                    pass = "postfx", name = "dry",
                    blocks = { { id = "grayscale" } }
                })"#,
            )
            .eval()
            .unwrap();
        assert!(entries.iter().any(|e| e == "fs_main"), "{entries:?}");
    }

    #[test]
    fn blocks_describes_each_block_and_its_params() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let (id, name, default, arity, runtime): (String, String, f32, usize, bool) = lua
            .load(
                r#"for _, b in ipairs(Shader.Blocks("postfx")) do
                     if b.id == "scanline" then
                       local p = b.params[2]
                       return b.id, p.name, p.default, p.arity, p.runtime
                     end
                   end"#,
            )
            .eval()
            .unwrap();
        let block = rusty_shadergen::blocks::find(PassKind::Postfx, "scanline").unwrap();
        assert_eq!(
            (id.as_str(), name.as_str()),
            ("scanline", block.params[1].name)
        );
        assert_eq!(
            (default, arity, runtime),
            (block.params[1].default, 1, true)
        );
    }

    #[test]
    fn a_choice_param_lists_its_names_and_defaults_to_the_first() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let (default, names): (String, String) = lua
            .load(
                r#"for _, b in ipairs(Shader.Blocks("postfx")) do
                     if b.id == "phosphor_mask" then
                       local k = b.params[1]
                       return k.default, table.concat(k.choices, ",")
                     end
                   end"#,
            )
            .eval()
            .unwrap();
        assert_eq!(
            (default.as_str(), names.as_str()),
            ("aperture", "aperture,shadow,slot")
        );
    }

    #[test]
    fn a_vector_default_comes_back_as_an_array_of_its_arity() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let lanes: usize = lua
            .load(
                r#"for _, b in ipairs(Shader.Blocks("surface")) do
                     if b.id == "tint" then return #b.params[1].default end
                   end"#,
            )
            .eval()
            .unwrap();
        assert_eq!(lanes, 3);
    }

    #[test]
    fn blocks_list_runtime_params_and_the_texture_slots_they_sample() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let (slot, runtime, none, stages): (String, bool, usize, String) = lua
            .load(
                r#"local d, t, u
                   for _, b in ipairs(Shader.Blocks("surface")) do
                     if b.id == "dissolve" then d = b end
                     if b.id == "tint" then t = b end
                     if b.id == "uv_scroll" then u = b end
                   end
                   return d.textures[1], d.params[1].runtime, #t.textures, t.stage .. u.stage"#,
            )
            .eval()
            .unwrap();
        assert_eq!((slot.as_str(), runtime, none), ("mask", true, 0));
        assert_eq!(stages, "coloruv");
    }

    #[test]
    fn a_custom_block_is_listed_and_runs_the_code_a_script_gives_it() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let (params, entries, refused): (usize, usize, String) = lua
            .load(
                r#"local listed
                   for _, b in ipairs(Shader.Blocks("surface")) do
                     if b.id == "custom" then listed = b end
                   end
                   local function own(bend)
                     return { pass = "surface", name = "own", blocks = { { id = "custom",
                       params = { bend = bend }, code = [[
                         fn custom(c: vec4<f32>, in: VertexOutput, bend: f32) -> vec4<f32> {
                             return c * bend;
                         }
                       ]] } } }
                   end
                   local ok, why = pcall(Shader.Validate, own(1e39))
                   return #listed.params, #Shader.Validate(own(2)), tostring(why)"#,
            )
            .eval()
            .unwrap();
        assert!(params == 0 && entries > 0);
        assert!(
            refused.contains("\"bend\" is not a finite number"),
            "{refused}"
        );
    }

    #[test]
    fn to_json_round_trips_back_to_a_recipe() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let json: String = lua
            .load(
                r#"return Shader.ToJson({
                    pass = "surface", name = "toon",
                    blocks = { { id = "toon_ramp", params = { steps = 3.0 } } }
                })"#,
            )
            .eval()
            .unwrap();
        let recipe: ShaderRecipe = crate::api::lua_json::recipe_from_lua(&mlua::Value::String(
            lua.create_string(&json).unwrap(),
        ))
        .expect("json parses");
        assert_eq!(recipe.name, "toon");
        assert_eq!(recipe.blocks[0].id, "toon_ramp");
    }
}
