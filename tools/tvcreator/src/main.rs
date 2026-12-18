//! TVCreator — дизайнер форм для tvision-rs.
//!
//! ```text
//! tvcreator                      открыть среду с новой формой
//! tvcreator форма.tvui           открыть форму
//! tvcreator --gen форма.tvui [-o файл.rs]
//!                                только сгенерировать код (как uic) — для build.rs и скриптов
//! tvcreator --gen-include форма.tvui [-o файл.rs]
//!                                вариант для include! (без #![…] и //!)
//! ```

use std::path::{Path, PathBuf};

use tvcreator::codegen;
use tvcreator::model::FormDoc;

fn usage() -> ! {
    eprintln!("TVCreator — дизайнер форм для tvision-rs\n");
    eprintln!("  tvcreator [форма.tvui]                    среда разработки");
    eprintln!("  tvcreator --gen форма.tvui [-o файл.rs] [--force]           сгенерировать код Rust");
    eprintln!("  tvcreator --gen-include форма.tvui [-o файл.rs] [--force]   вариант для include!");
    std::process::exit(2)
}

fn load_form(input: &Path) -> Result<FormDoc, String> {
    let doc = FormDoc::load(input)?;
    if !doc.problems().is_empty() {
        return Err(format!("{}:\n  {}", input.display(), doc.problems().join("\n  ")));
    }
    Ok(doc)
}

fn parse_gen_args(args: &[String]) -> Result<(&str, Option<PathBuf>, bool), String> {
    let input = args.get(1).filter(|s| !s.starts_with('-')).ok_or("Нужен файл .tvui")?;
    let (mut output, mut force) = (None, false);
    let mut rest = args[2..].iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--force" if !force => force = true,
            "-o" if output.is_none() => {
                let path = rest.next().filter(|s| !s.starts_with('-')).ok_or("После -o нужен путь")?;
                output = Some(PathBuf::from(path));
            }
            _ => return Err(format!("Неизвестный или повторный аргумент: {arg}")),
        }
    }
    Ok((input, output, force))
}

fn generate(input: &Path, output: Option<PathBuf>, for_include: bool, force: bool) -> Result<PathBuf, String> {
    let doc = load_form(input)?;
    let out = output.unwrap_or_else(|| codegen::output_path(input, &doc));
    let src = input.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut code = if for_include { codegen::generate_for_include(&doc, &src) } else { codegen::generate(&doc, &src) };
    if input.canonicalize().ok() == out.canonicalize().ok() && out.exists() {
        return Err("Файл Rust не может заменять исходную форму .tvui".into());
    }
    codegen::mark_output_source(&mut code, input, &out)?;
    codegen::write_output(&out, &code, force)?;
    Ok(out)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("--gen") | Some("--gen-include")) {
        let for_include = args.first().map(String::as_str) == Some("--gen-include");
        let (input, output, force) = parse_gen_args(&args).unwrap_or_else(|e| {
            eprintln!("{e}");
            usage()
        });
        match generate(Path::new(input), output, for_include, force) {
            Ok(out) => println!("{}", out.display()),
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
        return;
    }
    if args.iter().any(|a| a.starts_with('-')) {
        usage();
    }
    if let Err(e) = tvcreator::ide::run(args.first().map(PathBuf::from)) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_requires_explicit_force_and_keeps_source_form() {
        let root = std::env::temp_dir().join(format!("tvcreator-cli-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let input = root.join("form.tvui");
        let output = root.join("form.rs");
        FormDoc::new("CliForm").save(&input).unwrap();
        std::fs::write(&output, "// user code").unwrap();
        assert!(generate(&input, Some(output.clone()), false, false).is_err());
        assert_eq!(std::fs::read_to_string(&output).unwrap(), "// user code");
        assert!(generate(&input, Some(output.clone()), false, true).is_ok());
        assert!(generate(&input, Some(input.clone()), false, true).is_err());
        assert!(FormDoc::load(&input).is_ok());
        std::fs::remove_file(input).unwrap();
        std::fs::remove_file(output).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn generation_refuses_output_owned_by_another_form() {
        let root = std::env::temp_dir().join(format!("tvcreator-output-owner-{}", std::process::id()));
        std::fs::create_dir_all(root.join("other")).unwrap();
        let input = root.join("form.tvui");
        let other = root.join("other").join("form.tvui");
        let output = root.join("form.rs");
        let mut doc = FormDoc::new("Shared");
        doc.save(&input).unwrap();
        generate(&input, Some(output.clone()), false, false).unwrap();
        doc.title = "Updated".into();
        doc.save(&input).unwrap();
        generate(&input, Some(output.clone()), false, false).unwrap();
        let first = std::fs::read(&output).unwrap();
        doc.title = "From another directory".into();
        doc.save(&other).unwrap();
        assert!(generate(&other, Some(output.clone()), true, false).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), first);
        generate(&other, Some(output.clone()), true, true).unwrap();
        assert_ne!(std::fs::read(&output).unwrap(), first);
        assert!(generate(&input, Some(output.clone()), false, false).is_err());
        for path in [input, other, output] {
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(root.join("other")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn cli_rejects_ignored_arguments() {
        let parse = |s: &[&str]| parse_gen_args(&s.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map(|(_, p, force)| (p, force));
        assert!(parse(&["--gen", "form.tvui", "-o"]).is_err());
        assert!(parse(&["--gen", "form.tvui", "--unknown"]).is_err());
        assert_eq!(parse(&["--gen", "form.tvui", "--force", "-o", "form.rs"]).unwrap(), (Some("form.rs".into()), true));
    }
}
