use std::path::PathBuf;

use crate::{operands, WriteTargets};

/// `Paths(files)`, or `when_empty` when there are none.
fn paths_or(files: Vec<PathBuf>, when_empty: WriteTargets) -> WriteTargets {
    if files.is_empty() {
        when_empty
    } else {
        WriteTargets::Paths(files)
    }
}

/// The file operands of a tool whose options may take a value: `value_flags` (`-s`, `--size`) take the next argument, a letter
/// glued to its value (`-s10`) and any other option are skipped, and everything after `--` is a file.
fn files_skipping_option_values(args: &[String], value_flags: &[&str]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            files.extend(args[i + 1..].iter().map(PathBuf::from));
            break;
        }
        if value_flags.contains(&a.as_str()) {
            i += 2;
        } else if a.starts_with('-') {
            // covers `-s10` too: any option that is not a bare value flag takes no following argument
            i += 1;
        } else {
            files.push(PathBuf::from(a));
            i += 1;
        }
    }
    files
}

/// The operands as sources and the destination: the one named by GNU's `-t` (`--target-directory`), else the last operand.
/// None without at least one of each.
fn split_dest(args: &[String]) -> Option<(Vec<String>, String)> {
    let mut target = None;
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--" {
            rest.push(a.clone());
            rest.extend(it.by_ref().cloned());
        } else if let Some(dir) = a.strip_prefix("--target-directory=") {
            target = Some(dir.to_string());
        } else if a == "--target-directory" {
            target = it.next().cloned();
        } else if let Some((_, glued)) = a.strip_prefix('-').filter(|f| !f.starts_with('-')).and_then(|f| f.split_once('t')) {
            // `-t dir`, `-rt dir`, `-tdir`
            target = if glued.is_empty() { it.next().cloned() } else { Some(glued.to_string()) };
        } else {
            rest.push(a.clone());
        }
    }
    let mut sources: Vec<String> = operands(&rest).into_iter().cloned().collect();
    let dest = match target {
        Some(dir) => dir,
        None => sources.pop()?,
    };
    (!sources.is_empty()).then_some((sources, dest))
}

fn sources_and_dest(args: &[String]) -> Option<(Vec<PathBuf>, PathBuf)> {
    let (sources, dest) = split_dest(args)?;
    Some((sources.into_iter().map(PathBuf::from).collect(), PathBuf::from(dest)))
}

pub fn detect_tee_targets(args: &[String]) -> WriteTargets {
    paths_or(operands(args).into_iter().map(PathBuf::from).collect(), WriteTargets::None)
}

/// Where `sources` end up: inside `dest` when it is a folder, else `dest` itself.
fn into_dir(sources: &[PathBuf], dest: PathBuf) -> Vec<PathBuf> {
    if dest.is_dir() {
        sources.iter().filter_map(|s| s.file_name().map(|f| dest.join(f))).collect()
    } else {
        vec![dest]
    }
}

pub fn detect_mv_targets(args: &[String]) -> WriteTargets {
    let Some((sources, dest)) = sources_and_dest(args) else { return WriteTargets::AnyInCwd };
    let mut targets = into_dir(&sources, dest);
    targets.extend(sources);
    WriteTargets::Paths(targets)
}

pub fn detect_cp_targets(args: &[String]) -> WriteTargets {
    let Some((sources, dest)) = sources_and_dest(args) else { return WriteTargets::AnyInCwd };
    WriteTargets::Paths(into_dir(&sources, dest))
}

pub fn detect_ln_targets(args: &[String]) -> WriteTargets {
    if let Some((sources, dest)) = sources_and_dest(args) {
        return WriteTargets::Paths(into_dir(&sources, dest));
    }
    // one operand: the link is made in the current folder under the target's name
    match operands(args).first().and_then(|a| PathBuf::from(*a).file_name().map(PathBuf::from)) {
        Some(name) => WriteTargets::Paths(vec![name]),
        None => WriteTargets::AnyInCwd,
    }
}

pub fn detect_rm_targets(args: &[String]) -> WriteTargets {
    paths_or(operands(args).into_iter().map(PathBuf::from).collect(), WriteTargets::AnyInCwd)
}

pub fn detect_truncate_targets(args: &[String]) -> WriteTargets {
    paths_or(files_skipping_option_values(args, &["-s", "-r", "--size", "--reference"]), WriteTargets::AnyInCwd)
}

pub fn detect_chflags_targets(args: &[String]) -> WriteTargets {
    // First operand is the flag spec, the rest are files.
    paths_or(operands(args).into_iter().skip(1).map(PathBuf::from).collect(), WriteTargets::None)
}

pub fn detect_xattr_targets(args: &[String]) -> WriteTargets {
    let flags: String = args.iter().filter(|a| a.starts_with('-') && !a.starts_with("--")).flat_map(|a| a[1..].chars()).collect();
    let skip = if flags.contains('w') {
        2
    } else if flags.contains('d') {
        1
    } else if flags.contains('c') {
        0
    } else {
        return WriteTargets::None;
    };
    paths_or(operands(args).into_iter().skip(skip).map(PathBuf::from).collect(), WriteTargets::None)
}

pub fn detect_touch_targets(args: &[String]) -> WriteTargets {
    paths_or(files_skipping_option_values(args, &["-d", "-t", "-r", "--date", "--reference"]), WriteTargets::AnyInCwd)
}

/// `cp` and `mv`: the source operands and the destination. None for any other tool or without both.
pub fn copy_operands(tool: &str, args: &[String]) -> Option<(Vec<String>, String)> {
    if tool != "cp" && tool != "mv" {
        return None;
    }
    split_dest(args)
}

pub fn detect_fs_targets(tool: &str, args: &[String]) -> Option<WriteTargets> {
    match tool {
        "tee" => Some(detect_tee_targets(args)),
        "mv" => Some(detect_mv_targets(args)),
        "cp" => Some(detect_cp_targets(args)),
        "ln" => Some(detect_ln_targets(args)),
        "rm" => Some(detect_rm_targets(args)),
        "truncate" => Some(detect_truncate_targets(args)),
        "chflags" => Some(detect_chflags_targets(args)),
        "xattr" => Some(detect_xattr_targets(args)),
        "touch" => Some(detect_touch_targets(args)),
        _ => None,
    }
}
