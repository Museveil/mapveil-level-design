//! Project search traversal and ranking.

use super::scoring::{field_value_text, parse_prefix, score_match};
use super::{SearchHit, SearchHitKind, SearchOptions, SearchScope};
use crate::layer::LayerData;
use crate::project::Project;

/// Searches `project` and returns ranked [`SearchHit`] entries.
pub fn search_project(project: &Project, query: &str, opts: &SearchOptions) -> Vec<SearchHit> {
    let trimmed = query.trim();
    let entity_only = trimmed.starts_with('@');
    let (scope, clean_query) = parse_prefix(trimmed, opts.scope);
    let query_lower = clean_query.to_lowercase();

    let include_worlds = !entity_only
        && matches!(
            scope,
            SearchScope::All
                | SearchScope::LevelsAndWorlds
                | SearchScope::WorldsOnly
                | SearchScope::CurrentWorld(_)
        );
    let include_levels = !entity_only
        && matches!(
            scope,
            SearchScope::All
                | SearchScope::LevelsAndWorlds
                | SearchScope::LevelsOnly
                | SearchScope::CurrentLevel(_)
                | SearchScope::CurrentWorld(_)
        );
    let include_entities = !matches!(
        scope,
        SearchScope::Definitions
            | SearchScope::LevelsAndWorlds
            | SearchScope::LevelsOnly
            | SearchScope::WorldsOnly
    );
    let include_defs = !entity_only && matches!(scope, SearchScope::All | SearchScope::Definitions);

    let mut hits = Vec::new();

    // Worlds & Levels & Entity instances
    for world in &project.worlds {
        let in_active_world = opts.active_world == Some(world.id);
        let world_boost = if opts.prioritize_active_context && in_active_world {
            35
        } else {
            0
        };

        if include_worlds {
            let allow_world = match scope {
                SearchScope::CurrentWorld(wid) => world.id == wid,
                _ => true,
            };
            if allow_world {
                let extra = format!("world {} {}", world.id.0, world.iid.as_str());
                if let Some(score) = score_match(&query_lower, &world.name, &extra) {
                    let count = world.levels.len();
                    let subtitle = if count == 1 {
                        "World Â· 1 level".to_string()
                    } else {
                        format!("World Â· {count} levels")
                    };
                    hits.push(SearchHit {
                        kind: SearchHitKind::World(world.id),
                        title: world.name.clone(),
                        subtitle,
                        score: score + world_boost,
                    });
                }
            }
        }

        for level in &world.levels {
            let level_allowed = match scope {
                SearchScope::CurrentLevel(lid) => level.id == lid,
                SearchScope::CurrentWorld(wid) => world.id == wid,
                _ => true,
            };
            if !level_allowed {
                continue;
            }
            let in_active_level = opts.active_level == Some(level.id);
            let level_boost = if opts.prioritize_active_context {
                if in_active_level {
                    60
                } else if in_active_world {
                    30
                } else {
                    0
                }
            } else {
                0
            };

            if include_levels {
                let extra = format!("level {} {} {}", world.name, level.id.0, level.iid.as_str());
                if let Some(score) = score_match(&query_lower, &level.name, &extra) {
                    hits.push(SearchHit {
                        kind: SearchHitKind::Level {
                            world_id: world.id,
                            level_id: level.id,
                        },
                        title: level.name.clone(),
                        subtitle: format!(
                            "{} Â· {}x{}",
                            world.name, level.size_px.x, level.size_px.y
                        ),
                        score: score + level_boost,
                    });
                }
            }

            if include_entities {
                for layer in &level.layers {
                    let LayerData::Entities(entities) = &layer.data else {
                        continue;
                    };
                    for ent in entities {
                        let def_opt = project.defs.entity(ent.def_id);
                        let def_name = def_opt.map(|d| d.name.as_str()).unwrap_or("Entity");
                        let tags = def_opt.map(|d| d.tags.join(" ")).unwrap_or_default();
                        let mut extra = format!(
                            "entity #{} {} {} {} {}",
                            ent.id.0,
                            ent.iid.as_str(),
                            tags,
                            level.name,
                            world.name
                        );
                        let mut matched_field: Option<String> = None;
                        if opts.include_field_values {
                            for (fname, fval) in ent.fields.iter() {
                                if let Some(val_str) = field_value_text(fval) {
                                    extra.push(' ');
                                    extra.push_str(fname);
                                    extra.push(' ');
                                    extra.push_str(&val_str);
                                    if !query_lower.is_empty()
                                        && matched_field.is_none()
                                        && val_str.to_lowercase().contains(&query_lower)
                                    {
                                        matched_field = Some(format!("{fname}: {val_str}"));
                                    }
                                }
                            }
                        }
                        if let Some(score) = score_match(&query_lower, def_name, &extra) {
                            let subtitle = if let Some(mf) = matched_field {
                                format!("{} â€º {} Â· {mf}", world.name, level.name)
                            } else {
                                format!("{} â€º {} Â· #{}", world.name, level.name, ent.id.0)
                            };
                            hits.push(SearchHit {
                                kind: SearchHitKind::EntityInstance {
                                    world_id: world.id,
                                    level_id: level.id,
                                    entity_id: ent.id,
                                    def_id: ent.def_id,
                                },
                                title: def_name.to_string(),
                                subtitle,
                                score: score + level_boost,
                            });
                        }
                    }
                }
            }
        }
    }

    // Definitions
    if include_defs {
        for def in &project.defs.entities {
            let extra = format!("entity def {}", def.tags.join(" "));
            if let Some(score) = score_match(&query_lower, &def.name, &extra) {
                hits.push(SearchHit {
                    kind: SearchHitKind::EntityDef(def.id),
                    title: def.name.clone(),
                    subtitle: "Entity Def".to_string(),
                    score,
                });
            }
        }
        for def in &project.defs.layers {
            let extra = format!("layer def {:?}", def.kind);
            if let Some(score) = score_match(&query_lower, &def.name, &extra) {
                hits.push(SearchHit {
                    kind: SearchHitKind::LayerDef(def.id),
                    title: def.name.clone(),
                    subtitle: format!("Layer Def Â· {:?}", def.kind),
                    score,
                });
            }
        }
        for def in &project.defs.enums {
            let vals: String = def
                .values
                .iter()
                .map(|v| v.id.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let extra = format!("enum def {vals}");
            if let Some(score) = score_match(&query_lower, &def.name, &extra) {
                hits.push(SearchHit {
                    kind: SearchHitKind::EnumDef(def.id),
                    title: def.name.clone(),
                    subtitle: format!("Enum Def Â· {} values", def.values.len()),
                    score,
                });
            }
        }
        for def in &project.defs.tilesets {
            let extra = format!("tileset def {}", def.path);
            if let Some(score) = score_match(&query_lower, &def.name, &extra) {
                hits.push(SearchHit {
                    kind: SearchHitKind::TilesetDef(def.id),
                    title: def.name.clone(),
                    subtitle: "Tileset Def".to_string(),
                    score,
                });
            }
        }
        for field in &project.defs.level_fields {
            if let Some(score) = score_match(&query_lower, &field.name, "level field") {
                hits.push(SearchHit {
                    kind: SearchHitKind::LevelField(field.id),
                    title: field.name.clone(),
                    subtitle: "Level Field".to_string(),
                    score,
                });
            }
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    hits.truncate(opts.max_results.max(1));
    hits
}
