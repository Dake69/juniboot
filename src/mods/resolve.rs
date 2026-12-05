use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use super::{Diagnostic, Mod, Plan, PlannedMod};

pub(super) fn resolve(packages: BTreeMap<String, Mod>, plan: &mut Plan) {
    // The catalog's sorted IDs give both the graph and its output a stable order.
    let mods: Vec<_> = packages.values().collect();
    let indices: HashMap<_, _> = packages
        .keys()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    let mut requires = vec![Vec::new(); mods.len()];
    let mut dependents = vec![Vec::new(); mods.len()];
    let mut blocked = vec![false; mods.len()];
    let mut rejected = VecDeque::new();

    for (index, package) in mods.iter().enumerate() {
        for dependency in &package.manifest.dependencies {
            let key = dependency.id.to_ascii_lowercase();
            let issue = match indices.get(key.as_str()).copied() {
                None => Diagnostic::MissingDependency {
                    id: package.manifest.id.clone(),
                    dependency: dependency.id.clone(),
                },
                Some(target)
                    if package
                        .content_pack_for
                        .as_ref()
                        .is_some_and(|owner| owner.eq_ignore_ascii_case(&dependency.id))
                        && if package.compatibility {
                            !mods[target].compatibility || mods[target].assembly.is_none()
                        } else {
                            mods[target].native.is_none()
                        } =>
                {
                    Diagnostic::InvalidContentPackOwner {
                        id: package.manifest.id.clone(),
                        owner: mods[target].manifest.id.clone(),
                    }
                }
                Some(target) => {
                    let version = &mods[target].manifest.version;
                    if let Some(minimum) = &dependency.min_version
                        && version.cmp_precedence(minimum).is_lt()
                    {
                        Diagnostic::IncompatibleVersion {
                            id: package.manifest.id.clone(),
                            dependency: key,
                            minimum: minimum.clone(),
                            found: version.clone(),
                        }
                    } else {
                        requires[index].push(target);
                        dependents[target].push(index);
                        continue;
                    }
                }
            };
            plan.diagnostics.push(issue);
            if !std::mem::replace(&mut blocked[index], true) {
                rejected.push_back(index);
            }
        }
    }
    block_dependents(&mods, &dependents, &mut blocked, &mut rejected, plan);

    let mut remaining: Vec<_> = requires.iter().map(Vec::len).collect();
    let mut ready: BTreeSet<_> = (0..mods.len())
        .filter(|&index| !blocked[index] && remaining[index] == 0)
        .collect();
    while let Some(index) = ready.pop_first() {
        let package = mods[index];
        let manifest = &package.manifest;
        plan.mods.push(PlannedMod {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            assembly: package.assembly.clone(),
            native: package.native.clone(),
            entry_type: manifest.entry_type.clone(),
            compatibility: package.compatibility,
            content_pack_for: package.content_pack_for.clone(),
            api_manifest: package.api_manifest.clone(),
            textures: package.textures.clone(),
            root: package
                .manifest_path
                .parent()
                .expect("manifest is in a package")
                .to_owned(),
            load_from_disk: manifest.load_from_disk,
            requires: manifest
                .dependencies
                .iter()
                .map(|dependency| dependency.id.clone())
                .collect(),
        });
        for &dependent in &dependents[index] {
            if !blocked[dependent] {
                remaining[dependent] -= 1;
                if remaining[dependent] == 0 {
                    ready.insert(dependent);
                }
            }
        }
    }
    order_optional_dependencies(&mut plan.mods);

    let unresolved: Vec<_> = (0..mods.len())
        .map(|index| !blocked[index] && remaining[index] != 0)
        .collect();
    if !unresolved.contains(&true) {
        return;
    }
    for mut cycle in find_cycles(unresolved, &requires, &dependents) {
        cycle.sort_unstable();
        let members = cycle
            .iter()
            .map(|&index| mods[index].manifest.id.clone())
            .collect();
        plan.diagnostics
            .push(Diagnostic::DependencyCycle { members });
        for index in cycle {
            blocked[index] = true;
            rejected.push_back(index);
        }
    }
    block_dependents(&mods, &dependents, &mut blocked, &mut rejected, plan);
}

fn order_optional_dependencies(mods: &mut Vec<PlannedMod>) {
    if !mods
        .iter()
        .filter_map(|package| package.api_manifest.as_ref())
        .any(|manifest| manifest.optional_dependencies().next().is_some())
    {
        return;
    }

    let indices: HashMap<_, _> = mods
        .iter()
        .enumerate()
        .map(|(index, package)| (package.id.to_ascii_lowercase(), index))
        .collect();
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); mods.len()];
    let mut remaining = vec![0; mods.len()];
    for (index, package) in mods.iter().enumerate() {
        for required in &package.requires {
            let target = indices[&required.to_ascii_lowercase()];
            dependents[target].push(index);
            remaining[index] += 1;
        }
    }
    // Keep required dependencies intact and add only optional edges that can be honored.
    let mut changed = false;
    for (index, package) in mods.iter().enumerate() {
        let Some(manifest) = &package.api_manifest else {
            continue;
        };
        for (optional, minimum) in manifest.optional_dependencies() {
            let Some(&target) = indices.get(&optional.to_ascii_lowercase()) else {
                continue;
            };
            if minimum.is_some_and(|minimum| mods[target].version.cmp_precedence(minimum).is_lt())
                || dependents[target].contains(&index)
                || reaches(&dependents, index, target)
            {
                continue;
            }
            dependents[target].push(index);
            remaining[index] += 1;
            changed = true;
        }
    }
    if changed {
        let mut ready: BTreeSet<_> = (0..mods.len())
            .filter(|&index| remaining[index] == 0)
            .collect();
        let mut original: Vec<_> = mods.drain(..).map(Some).collect();
        while let Some(index) = ready.pop_first() {
            mods.push(original[index].take().expect("each mod is scheduled once"));
            for &dependent in &dependents[index] {
                remaining[dependent] -= 1;
                if remaining[dependent] == 0 {
                    ready.insert(dependent);
                }
            }
        }
    }
}

fn reaches(dependents: &[Vec<usize>], start: usize, target: usize) -> bool {
    let mut seen = vec![false; dependents.len()];
    let mut pending = vec![start];
    while let Some(next) = pending.pop() {
        if next == target {
            return true;
        }
        if !std::mem::replace(&mut seen[next], true) {
            pending.extend(dependents[next].iter().copied());
        }
    }
    false
}

fn block_dependents(
    mods: &[&Mod],
    dependents: &[Vec<usize>],
    blocked: &mut [bool],
    rejected: &mut VecDeque<usize>,
    plan: &mut Plan,
) {
    while let Some(index) = rejected.pop_front() {
        for &dependent in &dependents[index] {
            if !std::mem::replace(&mut blocked[dependent], true) {
                plan.diagnostics.push(Diagnostic::BlockedDependency {
                    id: mods[dependent].manifest.id.clone(),
                    dependency: mods[index].manifest.id.clone(),
                });
                rejected.push_back(dependent);
            }
        }
    }
}

// Kosaraju's two passes distinguish real cycles from the mods left waiting for them.
// Use explicit stacks so deeply nested packs do not consume the thread's call stack.
fn find_cycles(
    unresolved: Vec<bool>,
    requires: &[Vec<usize>],
    dependents: &[Vec<usize>],
) -> Vec<Vec<usize>> {
    let mut unseen = unresolved.clone();
    let mut order = Vec::new();
    let mut traversal = Vec::new();
    for (start, &unresolved) in unresolved.iter().enumerate() {
        if !unresolved || !unseen[start] {
            continue;
        }
        traversal.push((start, false));
        while let Some((index, leaving)) = traversal.pop() {
            if leaving {
                order.push(index);
            } else if std::mem::take(&mut unseen[index]) {
                traversal.push((index, true));
                traversal.extend(requires[index].iter().rev().map(|&next| (next, false)));
            }
        }
    }

    let mut unseen = unresolved;
    let mut stack = Vec::new();
    let mut cycles = Vec::new();
    for start in order.into_iter().rev() {
        if !std::mem::take(&mut unseen[start]) {
            continue;
        }
        let mut members = Vec::new();
        stack.push(start);
        while let Some(index) = stack.pop() {
            members.push(index);
            stack.extend(
                dependents[index]
                    .iter()
                    .copied()
                    .filter(|&next| std::mem::take(&mut unseen[next])),
            );
        }
        if members.len() > 1 || requires[start].contains(&start) {
            cycles.push(members);
        }
    }
    cycles
}
