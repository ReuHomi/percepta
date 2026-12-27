//! Regenerate the documentation with the same renderers as the desktop and CLI.
use image::RgbImage;
use percepta_core::{Experiment, Hybrid, Project, export_png, generate, manual};
use std::{path::PathBuf, sync::atomic::AtomicBool};

fn main() -> Result<(), String> {
    let dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| "figures".into());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cancel = AtomicBool::new(false);
    let save =
        |name: &str, img: &RgbImage| export_png(&dir.join(format!("{name}.png")), img, &cancel);
    let mut project = Project::open(std::path::Path::new("poster.json"))?;
    let poster = generate(&project, &cancel)?;
    save("source", &poster.original)?;
    save("poster", &poster.image)?;
    project.output.symmetric = true;
    save("symmetric", &generate(&project, &cancel)?.image)?;
    project.output.symmetric = false;
    project.output.long_side = 1536;
    save("manual", &manual(&project, &cancel)?)?;
    for (study, name, control) in [
        (
            Experiment::Wall(Default::default()),
            "wall",
            Some("aligned"),
        ),
        (Experiment::Hole(Default::default()), "hole", Some("hard")),
        (Experiment::Hybrid(Default::default()), "hybrid", None),
    ] {
        let mut p = Project::study(study);
        save(name, &generate(&p, &cancel)?.image)?;
        if let Some(name) = control {
            p.output.symmetric = true;
            save(name, &generate(&p, &cancel)?.image)?;
        }
    }
    save("moon", &Hybrid::moon())?;
    save("wings", &Hybrid::wings())?;
    Ok(())
}
