use super::sync_content_files::{
    project_type_for_file, sync_instance_content_files,
};
use crate::pack::install_from::{PackFileHash, PackFormat};
use crate::state::content_store::content_file_path;
use crate::state::instances::adapters::sqlite;
use crate::state::instances::{
    ContentEntry, ContentSet, ContentSourceKind, Instance,
    InstanceInstallCandidate, InstanceInstallTarget, InstanceLink,
};
use crate::state::{
    CacheBehaviour, CachedEntry, CachedFile, CachedFileUpdate, ContentFile,
    ContentItem, ContentItemOwner, ContentItemProject, ContentItemVersion,
    Dependency, LinkedModpackInfo, ModLoader, Organization, OwnerType, Project,
    ProjectType, ReleaseChannel, TeamMember, Version, VersionEnvironment,
    VersionV3,
};
use crate::util::fetch::{DownloadMeta, DownloadReason, FetchSemaphore};
use crate::{ErrorKind, State};
use anyhow::{Context, bail};
use dashmap::DashMap;
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
struct ResolvedContentScope {
    instance: Instance,
    content_set: ContentSet,
}

#[derive(Clone, Copy)]
enum ContentReadMode {
    Indexed,
    Reconcile,
}

#[derive(Clone, Copy, Debug)]
enum ContentFilter<'a> {
    All,
    ExcludeModpack(&'a ModpackIdentifiers),
    ExcludeSourceKind {
        source_kind: ContentSourceKind,
        exclude_untracked: bool,
    },
    OnlyModpack(&'a ModpackIdentifiers),
    OnlySourceKind {
        source_kind: ContentSourceKind,
        include_untracked: bool,
    },
}

pub(crate) async fn list_content_sets(
    instance_id: &str,
    pool: &SqlitePool,
) -> crate::Result<Vec<ContentSet>> {
    let instance = sqlite::instance_rows::get_instance_by_id(instance_id, pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;

    sqlite::content_rows::get_content_sets_for_instance(&instance.id, pool)
        .await
}

pub(crate) async fn get_content_projects(
    instance_id: &str,
    content_set_id: Option<&str>,
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
) -> crate::Result<DashMap<String, ContentFile>> {
    let resolved = resolve_content_scope_with_instance(
        instance_id,
        content_set_id,
        &state.pool,
    )
    .await?;

    content_projects_for_scope(
        &resolved,
        cache_behaviour,
        state,
        ContentFilter::All,
    )
    .await
}

pub(crate) async fn get_installed_project_ids_for_instance(
    instance_id: &str,
    content_set_id: Option<&str>,
    state: &State,
) -> crate::Result<Vec<String>> {
    let projects =
        get_content_projects(instance_id, content_set_id, None, state).await?;

    Ok(projects
        .into_iter()
        .filter_map(|(_, file)| {
            file.metadata.map(|metadata| metadata.project_id)
        })
        .collect::<HashSet<_>>()
        .into_iter()
        .collect())
}

#[derive(sqlx::FromRow)]
struct InstanceInstallCandidateRow {
    id: String,
    name: String,
    icon_path: Option<String>,
    game_version: String,
    loader: String,
    update_channel: String,
    installed: i64,
}

pub(crate) async fn get_instance_install_candidates(
    project_id: &str,
    project_type: ProjectType,
    targets: &[InstanceInstallTarget],
    pool: &SqlitePool,
) -> crate::Result<Vec<InstanceInstallCandidate>> {
    let rows = sqlx::query_as!(
        InstanceInstallCandidateRow,
        r#"
		SELECT
			i.id,
			i.name,
			i.icon_path,
			cs.game_version,
			cs.loader,
			i.update_channel,
			CASE
				WHEN EXISTS (
					SELECT 1
					FROM instance_content_entries entry
					INNER JOIN instance_files file
						ON file.id = entry.file_id
					WHERE entry.content_set_id = cs.id
						AND entry.project_id = ?
						AND file.missing = 0
				)
					THEN 1
				ELSE 0
			END AS "installed!: i64"
		FROM instances i
		INNER JOIN instance_content_sets cs
			ON cs.id = i.applied_content_set_id
		LEFT JOIN instance_links link
			ON link.instance_id = i.id
		WHERE COALESCE(link.link_kind, 'unmanaged') NOT IN (
			'server_project',
			'server_project_modpack'
		)
		ORDER BY i.name ASC
		"#,
        project_id,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let loader = ModLoader::from_string(&row.loader);
            let compatible = instance_matches_targets(
                project_type,
                &row.game_version,
                loader.as_str(),
                targets,
            );

            InstanceInstallCandidate {
                id: row.id,
                name: row.name,
                icon_path: row.icon_path,
                game_version: row.game_version,
                loader,
                update_channel: ReleaseChannel::from_key(&row.update_channel),
                installed: row.installed != 0,
                compatible,
            }
        })
        .collect())
}

fn instance_matches_targets(
    project_type: ProjectType,
    game_version: &str,
    loader: &str,
    targets: &[InstanceInstallTarget],
) -> bool {
    targets.iter().any(|target| {
        target.game_version == game_version
            && (project_type != ProjectType::Mod
                || target.loader == loader
                || target.loader == "datapack")
    })
}

pub(crate) async fn list_content(
    instance_id: &str,
    content_set_id: Option<&str>,
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
) -> crate::Result<Vec<ContentItem>> {
    list_content_inner(
        instance_id,
        content_set_id,
        cache_behaviour,
        false,
        ContentReadMode::Reconcile,
        state,
    )
    .await
}

pub(crate) async fn list_indexed_content(
    instance_id: &str,
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
) -> crate::Result<Vec<ContentItem>> {
    list_content_inner(
        instance_id,
        None,
        cache_behaviour,
        false,
        ContentReadMode::Indexed,
        state,
    )
    .await
}

pub(crate) async fn list_pack_content(
    instance_id: &str,
    state: &State,
) -> crate::Result<Vec<ContentItem>> {
    list_content_inner(
        instance_id,
        None,
        None,
        true,
        ContentReadMode::Reconcile,
        state,
    )
    .await
}

async fn list_content_inner(
    instance_id: &str,
    content_set_id: Option<&str>,
    cache_behaviour: Option<CacheBehaviour>,
    packs_only: bool,
    read_mode: ContentReadMode,
    state: &State,
) -> crate::Result<Vec<ContentItem>> {
    let resolved = resolve_content_scope_with_instance(
        instance_id,
        content_set_id,
        &state.pool,
    )
    .await?;
    let link = sqlite::instance_rows::get_instance_link(
        &resolved.instance.id,
        &state.pool,
    )
    .await?;
    let imported_modpack_scope = is_imported_modpack_scope(&link);
    let linked_modpack_source_kind = linked_modpack_source_kind(&link);
    let modpack_ids = if imported_modpack_scope {
        None
    } else {
        match linked_modpack_ids(&link) {
            Some((_, version_id)) => {
                get_cached_modpack_identifiers(&version_id, &state.pool).await?
            }
            None => None,
        }
    };
    let filter = if imported_modpack_scope {
        ContentFilter::ExcludeSourceKind {
            source_kind: ContentSourceKind::ImportedModpack,
            exclude_untracked: resolved.instance.install_stage
                != crate::state::InstanceInstallStage::Installed,
        }
    } else if let Some(ids) = modpack_ids.as_ref() {
        ContentFilter::ExcludeModpack(ids)
    } else if let Some(source_kind) = linked_modpack_source_kind {
        ContentFilter::ExcludeSourceKind {
            source_kind,
            exclude_untracked: true,
        }
    } else {
        ContentFilter::All
    };
    let files = content_projects_for_scope_inner(
        &resolved,
        cache_behaviour,
        state,
        filter,
        packs_only,
        read_mode,
    )
    .await?;
    let files = files.into_iter().collect::<Vec<_>>();

    let mut items = content_files_to_content_items(
        &resolved.instance,
        resolved.content_set.loader,
        &files,
        cache_behaviour,
        state,
    )
    .await?;
    mark_curseforge_updates(&mut items, &resolved.content_set);
    Ok(items)
}

/// Applies already-cached CurseForge update info synchronously so listing
/// never blocks on live CurseForge HTTP requests. The background
/// `refresh_content_updates` task populates the cache.
fn mark_curseforge_updates(
    items: &mut [ContentItem],
    content_set: &ContentSet,
) {
    let installed = items
        .iter()
        .filter(|item| {
            item.update_version_id.is_none()
                && item
                    .source_kind
                    .is_some_and(ContentSourceKind::has_curseforge_ids)
        })
        .filter_map(|item| {
            Some((
                item.project.as_ref()?.id.clone(),
                item.version.as_ref()?.id.clone(),
            ))
        })
        .collect::<Vec<_>>();
    if installed.is_empty() {
        return;
    }
    let updates = crate::api::curseforge_browse::cached_available_updates(
        &installed,
        &content_set.game_version,
        content_set.loader.as_str(),
    );
    for item in items {
        let Some(update) = item
            .project
            .as_ref()
            .and_then(|project| updates.get(&project.id))
        else {
            continue;
        };
        if item.version.as_ref().is_some_and(|v| &v.id != update) {
            item.has_update = true;
            item.update_version_id = Some(update.clone());
        }
    }
}

pub(crate) async fn list_linked_modpack_content(
    instance_id: &str,
    content_set_id: Option<&str>,
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
) -> crate::Result<Vec<ContentItem>> {
    let resolved = resolve_content_scope_with_instance(
        instance_id,
        content_set_id,
        &state.pool,
    )
    .await?;
    let Some(selection) =
        linked_modpack_selection(&resolved, false, state).await?
    else {
        return Ok(Vec::new());
    };
    let files = content_projects_for_scope_inner(
        &resolved,
        cache_behaviour,
        state,
        selection.filter(),
        false,
        ContentReadMode::Indexed,
    )
    .await?;
    let files = files.into_iter().collect::<Vec<_>>();

    content_files_to_content_items(
        &resolved.instance,
        resolved.content_set.loader,
        &files,
        cache_behaviour,
        state,
    )
    .await
}

pub(crate) async fn count_linked_modpack_content(
    instance_id: &str,
    state: &State,
) -> crate::Result<HashMap<ProjectType, u32>> {
    let mut counts = HashMap::new();
    for item in
        list_indexed_linked_modpack_content(instance_id, false, state).await?
    {
        *counts.entry(item.project_type).or_insert(0) += 1;
    }
    Ok(counts)
}

pub(crate) async fn list_indexed_linked_modpack_content(
    instance_id: &str,
    local_only: bool,
    state: &State,
) -> crate::Result<Vec<ContentItem>> {
    let resolved =
        resolve_content_scope_with_instance(instance_id, None, &state.pool)
            .await?;
    let Some(selection) =
        linked_modpack_selection(&resolved, local_only, state).await?
    else {
        return Ok(Vec::new());
    };
    let filter = selection.filter();
    let mut tx = state.pool.begin().await?;
    let files = sqlite::content_rows::get_instance_files(
        &resolved.instance.id,
        &mut *tx,
    )
    .await?;
    let entries = sqlite::content_rows::get_content_entries(
        &resolved.content_set.id,
        &mut *tx,
    )
    .await?;
    let locked_file_ids = sqlite::content_rows::get_locked_instance_file_ids(
        &resolved.instance.id,
        &mut *tx,
    )
    .await?;
    tx.commit().await?;
    let entries_by_file_id = entries
        .iter()
        .filter_map(|entry| {
            entry.file_id.as_deref().map(|file_id| (file_id, entry))
        })
        .collect::<HashMap<_, _>>();
    let files = files
        .into_iter()
        .filter(|file| {
            !file.missing
                && project_type_for_file(file).is_some()
                && !excluded_before_lookup(
                    filter,
                    &file.sha1,
                    entries_by_file_id.get(file.id.as_str()).copied(),
                )
        })
        .collect::<Vec<_>>();
    let file_info_by_hash = match filter {
        ContentFilter::OnlyModpack(ids) => {
            let hashes = files
                .iter()
                .filter(|file| !ids.hashes.contains(&file.sha1))
                .map(|file| file.sha1.as_str())
                .collect::<Vec<_>>();
            CachedEntry::get_cached_file_many(&hashes, &state.pool)
                .await?
                .into_iter()
                .map(|file| (file.hash.clone(), file))
                .collect::<HashMap<_, _>>()
        }
        _ => HashMap::new(),
    };

    let mut items = Vec::with_capacity(files.len());
    for file in files {
        let entry = entries_by_file_id.get(file.id.as_str()).copied();
        if let ContentFilter::OnlyModpack(ids) = filter
            && !ids.is_modpack_file(
                &file.sha1,
                file_info_by_hash.get(&file.sha1),
                entry.and_then(|entry| entry.project_id.as_deref()),
            )
        {
            continue;
        }
        if let Some(project_type) = project_type_for_file(&file) {
            items.push(ContentItem {
                file_name: file.file_name,
                file_path: file.relative_path,
                hash: Some(file.sha1.clone()),
                id: file.sha1,
                size: file.size,
                enabled: file.enabled
                    && entry.is_none_or(|entry| entry.enabled),
                locked: locked_file_ids.contains(&file.id),
                project_type,
                project: None,
                version: None,
                environment: None,
                owner: None,
                has_update: false,
                update_version_id: None,
                date_added: Some(file.modified_at.to_rfc3339()),
                source_kind: entry.map(|entry| entry.source_kind),
                embedded_metadata: None,
                synced_pack: None,
            });
        }
    }

    Ok(items)
}

enum LinkedModpackSelection {
    SourceKind {
        source_kind: ContentSourceKind,
        include_untracked: bool,
    },
    Identifiers(ModpackIdentifiers),
}

impl LinkedModpackSelection {
    fn filter(&self) -> ContentFilter<'_> {
        match self {
            Self::SourceKind {
                source_kind,
                include_untracked,
            } => ContentFilter::OnlySourceKind {
                source_kind: *source_kind,
                include_untracked: *include_untracked,
            },
            Self::Identifiers(ids) => ContentFilter::OnlyModpack(ids),
        }
    }
}

async fn linked_modpack_selection(
    resolved: &ResolvedContentScope,
    local_only: bool,
    state: &State,
) -> crate::Result<Option<LinkedModpackSelection>> {
    let link = sqlite::instance_rows::get_instance_link(
        &resolved.instance.id,
        &state.pool,
    )
    .await?;
    if is_imported_modpack_scope(&link) {
        return Ok(Some(LinkedModpackSelection::SourceKind {
            source_kind: ContentSourceKind::ImportedModpack,
            include_untracked: resolved.instance.install_stage
                != crate::state::InstanceInstallStage::Installed,
        }));
    }

    let Some((_, version_id)) = linked_modpack_ids(&link) else {
        return Ok(None);
    };
    if local_only {
        if let Some(ids) =
            get_cached_modpack_identifiers(&version_id, &state.pool).await?
        {
            return Ok(Some(LinkedModpackSelection::Identifiers(ids)));
        }
    } else {
        match get_modpack_identifiers(
            &version_id,
            &resolved.content_set,
            state,
            &state.pool,
            &state.api_semaphore,
        )
        .await
        {
            Ok(ids) => {
                return Ok(Some(LinkedModpackSelection::Identifiers(ids)));
            }
            Err(err) => {
                tracing::warn!("Failed to fetch modpack identifiers: {}", err);
            }
        }
    }

    Ok(linked_modpack_source_kind(&link).map(|source_kind| {
        LinkedModpackSelection::SourceKind {
            source_kind,
            include_untracked: true,
        }
    }))
}

pub(crate) async fn get_linked_modpack_info(
    instance_id: &str,
    content_set_id: Option<&str>,
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
) -> crate::Result<Option<LinkedModpackInfo>> {
    if sqlite::instance_rows::get_instance_by_id(instance_id, &state.pool)
        .await?
        .is_none()
    {
        return Ok(None);
    }
    let resolved = resolve_content_scope_with_instance(
        instance_id,
        content_set_id,
        &state.pool,
    )
    .await?;
    let Some((project_id, version_id)) =
        linked_modpack_ids_for_instance(&resolved.instance.id, &state.pool)
            .await?
    else {
        return Ok(None);
    };
    if project_id.starts_with("cf-") {
        return get_curseforge_linked_modpack_info(&project_id, &version_id)
            .await;
    }
    let (project, version) = tokio::try_join!(
        CachedEntry::get_project(
            &project_id,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        ),
        CachedEntry::get_version(
            &version_id,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        ),
    )?;
    let version_project_id = version
        .as_ref()
        .filter(|version| version.project_id != project_id)
        .map(|version| version.project_id.clone());
    let project = if let Some(version_project_id) = version_project_id {
        CachedEntry::get_project(
            &version_project_id,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        )
        .await?
        .or(project)
    } else {
        project
    };
    let project = project.ok_or(ErrorKind::InputError(format!(
        "linked modpack project {project_id} not found"
    )))?;
    let owner = if let Some(org_id) = &project.organization {
        let org = CachedEntry::get_organization(
            org_id,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        )
        .await?;
        org.map(|org| ContentItemOwner {
            id: org.id,
            name: org.name,
            avatar_url: org.icon_url,
            owner_type: OwnerType::Organization,
            external_url: None,
        })
    } else {
        let team = CachedEntry::get_team(
            &project.team,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        )
        .await?;
        team.and_then(|team| {
            team.into_iter()
                .find(|member| member.is_owner)
                .map(|member| ContentItemOwner {
                    id: member.user.id,
                    name: member.user.username,
                    avatar_url: member.user.avatar_url,
                    owner_type: OwnerType::User,
                    external_url: None,
                })
        })
    };
    let update = match &version {
        Some(version) => linked_modpack_update(
            version,
            resolved.instance.update_channel,
            cache_behaviour,
            state,
        )
        .await?
        .map(|update| (version, update)),
        None => None,
    };
    let update_version = match update {
        Some((installed_version, update)) => CachedEntry::get_version(
            &update.update_version_id,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        )
        .await?
        .filter(|update_version| {
            update_version.project_id == installed_version.project_id
        }),
        None => None,
    };
    let update_version_id = update_version
        .as_ref()
        .map(|update_version| update_version.id.clone());
    let has_update = update_version.is_some();

    Ok(Some(LinkedModpackInfo {
        project,
        version,
        owner,
        has_update,
        update_version_id,
        update_version,
    }))
}

async fn get_curseforge_linked_modpack_info(
    project_id: &str,
    version_id: &str,
) -> crate::Result<Option<LinkedModpackInfo>> {
    if crate::api::curseforge_metadata::api_key().is_none() {
        return Ok(None);
    }

    let (cf_project, cf_files) = tokio::try_join!(
        crate::api::curseforge_browse::get_project(project_id),
        crate::api::curseforge_browse::get_files(project_id, None, None),
    )?;

    let parse_ts = |value: Option<&str>| {
        value
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or_else(chrono::Utc::now)
    };

    let to_version = |file: &crate::api::curseforge_browse::ProjectFile| {
        let loaders = if file.loaders.is_empty() {
            vec!["minecraft".to_string()]
        } else {
            file.loaders.clone()
        };
        crate::state::Version {
            id: file.id.clone(),
            project_id: cf_project.id.clone(),
            author_id: cf_project
                .authors
                .first()
                .and_then(|author| author.id.clone())
                .unwrap_or_default(),
            featured: false,
            name: file.name.clone(),
            version_number: file.name.clone(),
            changelog: None,
            changelog_url: None,
            date_published: parse_ts(file.date_published.as_deref()),
            downloads: file.downloads.min(u32::MAX as u64) as u32,
            version_type: file.version_type.to_string(),
            files: Vec::new(),
            dependencies: Vec::new(),
            game_versions: file.game_versions.clone(),
            loaders,
        }
    };

    let current_file = cf_files.iter().find(|file| file.id == version_id);
    let version = current_file.map(to_version);

    let latest_file = cf_files
        .iter()
        .max_by(|a, b| a.date_published.cmp(&b.date_published));
    let update_version = match (current_file, latest_file) {
        (Some(current), Some(latest))
            if latest.id != current.id
                && latest.date_published > current.date_published =>
        {
            Some(to_version(latest))
        }
        _ => None,
    };
    let update_version_id =
        update_version.as_ref().map(|version| version.id.clone());
    let has_update = update_version.is_some();

    let project = crate::state::Project {
        id: cf_project.id.clone(),
        slug: cf_project.slug.clone(),
        project_type: cf_project.project_type.clone(),
        team: String::new(),
        organization: None,
        title: cf_project.name.clone(),
        description: cf_project.summary.clone(),
        body: String::new(),
        published: parse_ts(cf_project.date_created.as_deref()),
        updated: parse_ts(cf_project.date_modified.as_deref()),
        approved: None,
        status: "approved".to_string(),
        license: crate::state::License {
            id: String::new(),
            name: String::new(),
            url: None,
        },
        client_side: crate::state::SideType::Unknown,
        server_side: crate::state::SideType::Unknown,
        downloads: cf_project.downloads.min(u32::MAX as u64) as u32,
        followers: cf_project.follows.clamp(0, u32::MAX as i64) as u32,
        categories: cf_project
            .categories
            .iter()
            .map(|c| c.slug.clone())
            .collect(),
        additional_categories: Vec::new(),
        game_versions: cf_project.game_versions.clone(),
        loaders: cf_project.loaders.clone(),
        versions: cf_files.iter().map(|f| f.id.clone()).collect(),
        icon_url: cf_project.icon_url.clone(),
        raw_icon_url: cf_project.icon_url.clone(),
        issues_url: cf_project.issues_url.clone(),
        source_url: cf_project.source_url.clone(),
        wiki_url: cf_project.wiki_url.clone(),
        discord_url: None,
        donation_urls: None,
        gallery: Vec::new(),
        color: None,
    };

    let owner = cf_project.authors.first().map(|author| ContentItemOwner {
        id: author.id.clone().unwrap_or_else(|| author.name.clone()),
        name: author.name.clone(),
        avatar_url: author.avatar_url.clone(),
        owner_type: OwnerType::User,
        external_url: author.url.clone(),
    });

    Ok(Some(LinkedModpackInfo {
        project,
        version,
        owner,
        has_update,
        update_version_id,
        update_version,
    }))
}

pub(crate) async fn dependencies_to_content_items(
    dependencies: &[Dependency],
    cache_behaviour: Option<CacheBehaviour>,
    pool: &SqlitePool,
    fetch_semaphore: &FetchSemaphore,
) -> crate::Result<Vec<ContentItem>> {
    let project_ids = dependencies
        .iter()
        .filter_map(|dependency| dependency.project_id.clone())
        .collect::<HashSet<_>>();
    if project_ids.is_empty() {
        return Ok(Vec::new());
    }
    let version_ids = dependencies
        .iter()
        .filter_map(|dependency| dependency.version_id.clone())
        .collect::<HashSet<_>>();
    let meta = resolve_metadata(
        &project_ids,
        &version_ids,
        cache_behaviour,
        pool,
        fetch_semaphore,
    )
    .await?;
    let mut items = dependencies
        .iter()
        .filter_map(|dependency| {
            let project_id = dependency.project_id.as_ref()?;
            let project = meta
                .projects
                .iter()
                .find(|project| &project.id == project_id)?;
            let version =
                dependency.version_id.as_ref().and_then(|version_id| {
                    meta.versions
                        .iter()
                        .find(|version| &version.id == version_id)
                });
            let owner =
                resolve_owner(project, &meta.teams, &meta.organizations);
            let project_type =
                project_type_from_api_name(&project.project_type);

            Some(ContentItem {
                synced_pack: None,
                file_name: version
                    .and_then(|version| version.files.first())
                    .map(|file| file.filename.clone())
                    .unwrap_or_else(|| {
                        format!(
                            "{}.jar",
                            project.slug.as_deref().unwrap_or(&project.id)
                        )
                    }),
                file_path: String::new(),
                id: String::new(),
                size: version
                    .and_then(|version| version.files.first())
                    .map(|file| file.size as u64)
                    .unwrap_or(0),
                hash: version
                    .and_then(|version| version.files.first())
                    .and_then(|file| file.hashes.get("sha1").cloned()),
                enabled: true,
                locked: false,
                project_type,
                project: Some(content_item_project(project)),
                version: version.map(|version| ContentItemVersion {
                    id: version.id.clone(),
                    version_number: version.version_number.clone(),
                    file_name: version
                        .files
                        .first()
                        .map(|file| file.filename.clone())
                        .unwrap_or_default(),
                    date_published: Some(version.date_published.to_rfc3339()),
                }),
                environment: resolve_environment(
                    dependency.version_id.as_deref(),
                    &meta.versions_v3,
                ),
                owner,
                has_update: false,
                update_version_id: None,
                date_added: None,
                source_kind: None,
                embedded_metadata: None,
            })
        })
        .collect::<Vec<_>>();
    sort_content_items(&mut items);

    Ok(items)
}

async fn resolve_content_scope_with_instance(
    instance_id: &str,
    content_set_id: Option<&str>,
    pool: &SqlitePool,
) -> crate::Result<ResolvedContentScope> {
    let instance = sqlite::instance_rows::get_instance_by_id(instance_id, pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let content_set = match content_set_id {
        Some(content_set_id) => {
            let content_set =
                sqlite::content_rows::get_content_set(content_set_id, pool)
                    .await?
                    .ok_or(ErrorKind::InputError(format!(
                        "unknown content set {content_set_id}"
                    )))?;

            if content_set.instance_id != instance.id {
                bail!(ErrorKind::InputError(format!(
                    "content set {content_set_id} does not belong to instance {}",
                    instance.id
                )));
            }

            content_set
        }
        None => {
            sqlite::content_rows::get_applied_content_set(&instance.id, pool)
                .await?
                .ok_or(ErrorKind::InputError(format!(
                    "instance {} has no applied content set",
                    instance.id
                )))?
        }
    };

    Ok(ResolvedContentScope {
        instance,
        content_set,
    })
}

async fn content_projects_for_scope(
    resolved: &ResolvedContentScope,
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
    filter: ContentFilter<'_>,
) -> crate::Result<DashMap<String, ContentFile>> {
    content_projects_for_scope_inner(
        resolved,
        cache_behaviour,
        state,
        filter,
        false,
        ContentReadMode::Reconcile,
    )
    .await
}

async fn content_projects_for_scope_inner(
    resolved: &ResolvedContentScope,
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
    filter: ContentFilter<'_>,
    packs_only: bool,
    read_mode: ContentReadMode,
) -> crate::Result<DashMap<String, ContentFile>> {
    let (mut files, entries, locked_file_ids) = match read_mode {
        ContentReadMode::Indexed => tokio::try_join!(
            sqlite::content_rows::get_instance_files(
                &resolved.instance.id,
                &state.pool,
            ),
            sqlite::content_rows::get_content_entries(
                &resolved.content_set.id,
                &state.pool,
            ),
            sqlite::content_rows::get_locked_instance_file_ids(
                &resolved.instance.id,
                &state.pool,
            ),
        )?,
        ContentReadMode::Reconcile => {
            let files =
                sync_instance_content_files(&resolved.instance, state).await?;
            let (entries, locked_file_ids) = tokio::try_join!(
                sqlite::content_rows::get_content_entries(
                    &resolved.content_set.id,
                    &state.pool,
                ),
                sqlite::content_rows::get_locked_instance_file_ids(
                    &resolved.instance.id,
                    &state.pool,
                ),
            )?;
            (files, entries, locked_file_ids)
        }
    };
    if packs_only {
        files.retain(|file| {
            matches!(
                project_type_for_file(file),
                Some(ProjectType::ResourcePack | ProjectType::DataPack),
            )
        });
    }
    let entries_by_file_id = entries
        .iter()
        .filter_map(|entry| {
            entry.file_id.as_deref().map(|file_id| (file_id, entry))
        })
        .collect::<HashMap<_, _>>();
    files.retain(|file| {
        !file.missing
            && project_type_for_file(file).is_some()
            && !excluded_before_lookup(
                filter,
                &file.sha1,
                entries_by_file_id.get(file.id.as_str()).copied(),
            )
    });
    let hashes = files
        .iter()
        .filter(|file| {
            !entries_by_file_id
                .get(file.id.as_str())
                .is_some_and(|entry| entry.source_kind.has_curseforge_ids())
        })
        .map(|file| file.sha1.as_str())
        .collect::<Vec<_>>();
    let file_info = if hashes.is_empty() {
        Vec::new()
    } else {
        CachedEntry::get_file_many(
            &hashes,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        )
        .await?
    };
    let file_info_by_hash = file_info
        .into_iter()
        .map(|file| (file.hash.clone(), file))
        .collect::<HashMap<_, _>>();
    let installed_channels = if packs_only {
        HashMap::new()
    } else {
        get_installed_update_channels(
            &file_info_by_hash,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        )
        .await?
    };
    let update_keys = files
        .iter()
        .filter(|_| !packs_only)
        .filter(|file| file_info_by_hash.contains_key(&file.sha1))
        .filter_map(|file| {
            let project_type = project_type_for_file(file)?;
            let channel = resolved.instance.update_channel.least_stable(
                installed_channels
                    .get(&file.sha1)
                    .copied()
                    .unwrap_or(resolved.instance.update_channel),
            );
            Some(file_update_cache_key(
                &file.sha1,
                project_type,
                &resolved.content_set,
                channel,
            ))
        })
        .collect::<Vec<_>>();
    let update_key_refs =
        update_keys.iter().map(String::as_str).collect::<Vec<_>>();
    let file_updates = if matches!(
        cache_behaviour,
        Some(CacheBehaviour::MustRevalidate | CacheBehaviour::Bypass)
    ) {
        CachedEntry::get_file_update_many(
            &update_key_refs,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        )
        .await?
    } else {
        CachedEntry::get_cached_file_update_many(&update_key_refs, &state.pool)
            .await?
    };
    let mut updates_by_hash =
        super::check_content_updates::resolve_update_versions(
            file_updates,
            cache_behaviour,
            state,
        )
        .await?;
    let output = DashMap::new();

    for file in files {
        let Some(project_type) = project_type_for_file(&file) else {
            continue;
        };
        let metadata = file_info_by_hash.get(&file.sha1).cloned();
        let entry = entries_by_file_id.get(file.id.as_str()).copied();
        let entry_project_id =
            entry.and_then(|entry| entry.project_id.as_deref());

        match filter {
            ContentFilter::ExcludeModpack(ids)
                if ids.is_modpack_file(
                    &file.sha1,
                    metadata.as_ref(),
                    entry_project_id,
                ) =>
            {
                continue;
            }
            ContentFilter::OnlyModpack(ids) => {
                if !ids.is_modpack_file(
                    &file.sha1,
                    metadata.as_ref(),
                    entry_project_id,
                ) {
                    continue;
                }
            }
            ContentFilter::All
            | ContentFilter::ExcludeModpack(_)
            | ContentFilter::ExcludeSourceKind { .. }
            | ContentFilter::OnlySourceKind { .. } => {}
        }

        let update_version_id = metadata.as_ref().and_then(|metadata| {
            let project_id = entry
                .and_then(|entry| entry.project_id.as_deref())
                .unwrap_or(&metadata.project_id);
            if metadata.project_id != project_id {
                return None;
            }
            let versions =
                updates_by_hash.remove(&file.sha1).unwrap_or_default();
            if versions
                .iter()
                .any(|version| version.id == metadata.version_id)
            {
                return None;
            }
            versions
                .into_iter()
                .find(|version| version.project_id == project_id)
                .map(|version| version.id)
        });

        output.insert(
            file.relative_path.clone(),
            ContentFile {
                on_disk_path: content_file_path(&file),
                update_version_id,
                hash: file.sha1,
                file_name: file.file_name,
                enabled: entry.map_or(file.enabled, |entry| {
                    entry.enabled && file.enabled
                }),
                locked: locked_file_ids.contains(&file.id),
                size: file.size,
                metadata: file_metadata_from_entry_or_cache(entry, metadata),
                project_type,
                source_kind: entry.map(|entry| entry.source_kind),
            },
        );
    }

    Ok(output)
}

fn excluded_before_lookup(
    filter: ContentFilter<'_>,
    hash: &str,
    entry: Option<&ContentEntry>,
) -> bool {
    match filter {
        ContentFilter::All | ContentFilter::OnlyModpack(_) => false,
        ContentFilter::ExcludeModpack(ids) => ids.is_modpack_file(
            hash,
            None,
            entry.and_then(|entry| entry.project_id.as_deref()),
        ),
        ContentFilter::ExcludeSourceKind {
            source_kind,
            exclude_untracked,
        } => entry.map_or(exclude_untracked, |entry| {
            entry.source_kind.counts_as(source_kind)
        }),
        ContentFilter::OnlySourceKind {
            source_kind,
            include_untracked,
        } => !entry.map_or(include_untracked, |entry| {
            entry.source_kind.counts_as(source_kind)
        }),
    }
}

#[cfg(test)]
mod source_filter_tests {
    use super::*;

    #[test]
    fn pack_membership_is_consistent_before_metadata_lookup() {
        use ContentSourceKind::*;

        for (pack, source, belongs) in [
            (ImportedModpack, Some(CurseForgeModpack), true),
            (ImportedModpack, Some(ImportedModpack), true),
            (ImportedModpack, Some(CurseForge), false),
            (ImportedModpack, Some(Local), false),
            (ImportedModpack, None, false),
            (ModrinthModpack, Some(ModrinthModpack), true),
            (ModrinthModpack, Some(CurseForgeModpack), false),
            (ServerProject, Some(ServerProject), true),
            (ServerProject, Some(SharedInstance), false),
        ] {
            let entry = source.map(|source_kind| ContentEntry {
                id: String::new(),
                instance_id: String::new(),
                content_set_id: String::new(),
                file_id: None,
                project_type: ProjectType::Mod,
                project_id: None,
                version_id: None,
                source_kind,
                server_requirement:
                    crate::state::instances::ContentRequirement::Unknown,
                client_requirement:
                    crate::state::instances::ContentRequirement::Unknown,
                enabled: true,
                added_at: chrono::DateTime::UNIX_EPOCH,
                modified_at: chrono::DateTime::UNIX_EPOCH,
            });
            for include_untracked in [false, true] {
                let expected =
                    belongs || (include_untracked && entry.is_none());
                let managed = ContentFilter::OnlySourceKind {
                    source_kind: pack,
                    include_untracked,
                };
                let additional = ContentFilter::ExcludeSourceKind {
                    source_kind: pack,
                    exclude_untracked: include_untracked,
                };
                assert_eq!(
                    !excluded_before_lookup(managed, "", entry.as_ref()),
                    expected,
                    "managed {source:?} for {pack:?}",
                );
                assert_eq!(
                    excluded_before_lookup(additional, "", entry.as_ref()),
                    expected,
                    "additional {source:?} for {pack:?}",
                );
            }
        }
    }
}

async fn get_installed_update_channels(
    file_info_by_hash: &HashMap<String, CachedFile>,
    cache_behaviour: Option<CacheBehaviour>,
    pool: &SqlitePool,
    fetch_semaphore: &FetchSemaphore,
) -> crate::Result<HashMap<String, ReleaseChannel>> {
    let version_ids = file_info_by_hash
        .values()
        .map(|file| file.version_id.as_str())
        .collect::<HashSet<_>>();
    if version_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let version_id_refs = version_ids.iter().copied().collect::<Vec<_>>();
    let versions = CachedEntry::get_version_many(
        &version_id_refs,
        cache_behaviour,
        pool,
        fetch_semaphore,
    )
    .await?;
    let channels_by_version_id = versions
        .into_iter()
        .map(|version| {
            (
                version.id,
                ReleaseChannel::from_version_type(&version.version_type),
            )
        })
        .collect::<HashMap<_, _>>();

    Ok(file_info_by_hash
        .iter()
        .filter_map(|(hash, file)| {
            channels_by_version_id
                .get(&file.version_id)
                .copied()
                .map(|channel| (hash.clone(), channel))
        })
        .collect())
}

fn file_update_cache_key(
    hash: &str,
    project_type: ProjectType,
    content_set: &ContentSet,
    channel: ReleaseChannel,
) -> String {
    let loader_key = if project_type == ProjectType::Mod {
        content_set.loader.as_str().to_string()
    } else {
        project_type.get_loaders().join("+")
    };

    format!(
        "{}-{}-{}-{}",
        hash,
        loader_key,
        channel.key(),
        content_set.game_version
    )
}

async fn content_files_to_content_items(
    instance: &Instance,
    loader: ModLoader,
    files: &[(String, ContentFile)],
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
) -> crate::Result<Vec<ContentItem>> {
    // Noctrinth's own: a CurseForge file's entry carries CurseForge's numeric
    // ids in the same two columns a Modrinth file's carries Modrinth's, so the
    // two have to be told apart before either is looked up. Asking Modrinth
    // about "627196" was never going to answer, and asking it three hundred
    // times per listing is what a pack installed from a CurseForge zip did.
    let is_curseforge = |file: &ContentFile| {
        file.source_kind
            .is_some_and(crate::state::ContentSourceKind::has_curseforge_ids)
    };
    let ids_of = |curseforge: bool, version: bool| {
        files
            .iter()
            .filter(|(_, file)| is_curseforge(file) == curseforge)
            .filter_map(|(_, file)| {
                file.metadata.as_ref().map(|metadata| {
                    if version {
                        metadata.version_id.clone()
                    } else {
                        metadata.project_id.clone()
                    }
                })
            })
            .collect::<HashSet<_>>()
    };
    let project_ids = ids_of(false, false);
    let version_ids = ids_of(false, true);
    let mut curseforge_project_ids = ids_of(true, false);
    let mut curseforge_file_ids = ids_of(true, true);

    let instance_path = state.directories.instances_dir().join(&instance.path);
    // Noctrinth's own: a file with no ids at all — dropped in by hand, or
    // brought over from a launcher that never wrote them down — may still be
    // a CurseForge file, and CurseForge can say which from its content.
    let unidentified = files
        .iter()
        .filter(|(_, file)| file.metadata.is_none())
        .map(|(_, file)| {
            (file.hash.clone(), instance_path.join(&file.on_disk_path))
        })
        .collect::<Vec<_>>();

    let paths = files
        .iter()
        .map(|(_, file)| instance_path.join(&file.on_disk_path))
        .collect::<Vec<_>>();

    let (
        meta,
        (fingerprinted, curseforge),
        embedded_metadata,
        modification_times,
    ) = tokio::join!(
        resolve_metadata(
            &project_ids,
            &version_ids,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        ),
        async {
            let fingerprinted =
                crate::api::curseforge_metadata::identify(&unidentified, state)
                    .await;
            // From now on the entries themselves say what these files are.
            if let Err(error) = crate::api::curseforge_metadata::adopt(
                &instance.id,
                &fingerprinted,
                state,
            )
            .await
            {
                tracing::warn!(
                    "Could not record recognised CurseForge files: {error}"
                );
            }
            for ids in fingerprinted.values() {
                curseforge_project_ids.insert(ids.project_id.clone());
                curseforge_file_ids.insert(ids.version_id.clone());
            }
            let curseforge = crate::api::curseforge_metadata::resolve(
                &curseforge_project_ids,
                &curseforge_file_ids,
                state,
            )
            .await;
            (fingerprinted, curseforge)
        },
        super::embedded_content_metadata::resolve_embedded_content_metadata(
            instance, loader, files, state,
        ),
        tokio::task::spawn_blocking(move || {
            paths
                .iter()
                .map(|path| {
                    std::fs::metadata(path)
                        .and_then(|metadata| metadata.modified())
                        .ok()
                        .map(|time| {
                            chrono::DateTime::<chrono::Utc>::from(time)
                                .to_rfc3339()
                        })
                })
                .collect::<Vec<Option<String>>>()
        }),
    );
    let meta = meta?;
    let embedded_metadata = embedded_metadata?;
    let modification_times = modification_times?;

    let projects_by_id: HashMap<&str, &Project> = meta
        .projects
        .iter()
        .map(|project| (project.id.as_str(), project))
        .collect();
    let versions_by_id: HashMap<&str, &Version> = meta
        .versions
        .iter()
        .map(|version| (version.id.as_str(), version))
        .collect();
    let env_by_version_id: HashMap<&str, VersionEnvironment> = meta
        .versions_v3
        .iter()
        .filter_map(|version| {
            version.environment.map(|env| (version.id.as_str(), env))
        })
        .collect();
    let orgs_by_id: HashMap<&str, &Organization> = meta
        .organizations
        .iter()
        .map(|org| (org.id.as_str(), org))
        .collect();
    let team_owners_by_id: HashMap<&str, &TeamMember> = meta
        .teams
        .iter()
        .filter_map(|team| {
            let team_id = team.first()?.team_id.as_str();
            let owner = team.iter().find(|member| member.is_owner)?;
            Some((team_id, owner))
        })
        .collect();

    let mut items = files
        .iter()
        .enumerate()
        .map(|(index, (path, file))| {
            let project = file.metadata.as_ref().and_then(|metadata| {
                projects_by_id.get(metadata.project_id.as_str()).copied()
            });
            let version = file.metadata.as_ref().and_then(|metadata| {
                versions_by_id.get(metadata.version_id.as_str()).copied()
            });
            let owner = project.and_then(|project| {
                if let Some(org_id) = &project.organization {
                    orgs_by_id.get(org_id.as_str()).map(|organization| {
                        ContentItemOwner {
                            id: organization.id.clone(),
                            name: organization.name.clone(),
                            avatar_url: organization.icon_url.clone(),
                            owner_type: OwnerType::Organization,
                            external_url: None,
                        }
                    })
                } else {
                    team_owners_by_id.get(project.team.as_str()).map(|member| {
                        ContentItemOwner {
                            id: member.user.id.clone(),
                            name: member.user.username.clone(),
                            avatar_url: member.user.avatar_url.clone(),
                            owner_type: OwnerType::User,
                            external_url: None,
                        }
                    })
                }
            });
            // Noctrinth's own: what CurseForge answered, in the shape the row
            // draws. Only reached for a file whose ids were CurseForge's, or
            // that had none and CurseForge recognised, so it can never stand
            // in for a Modrinth answer.
            let curseforge_meta = file
                .metadata
                .as_ref()
                .filter(|_| is_curseforge(file))
                .or_else(|| fingerprinted.get(&file.hash))
                .map(|metadata| {
                    (
                        curseforge.projects.get(&metadata.project_id),
                        curseforge.files.get(&metadata.version_id),
                    )
                });
            let curseforge_project =
                curseforge_meta.and_then(|(project, _)| project);
            let curseforge_file = curseforge_meta.and_then(|(_, file)| file);

            ContentItem {
                synced_pack: None,
                file_name: file.file_name.clone(),
                file_path: path.clone(),
                id: file.hash.clone(),
                size: file.size,
                hash: Some(file.hash.clone()),
                enabled: file.enabled,
                locked: file.locked,
                project_type: file.project_type,
                project: project.map(content_item_project).or_else(|| {
                    curseforge_project.map(curseforge_content_item_project)
                }),
                version: version
                    .map(|version| ContentItemVersion {
                        id: version.id.clone(),
                        version_number: version.version_number.clone(),
                        file_name: file.file_name.clone(),
                        date_published: Some(
                            version.date_published.to_rfc3339(),
                        ),
                    })
                    .or_else(|| {
                        curseforge_file.map(|cf_file| ContentItemVersion {
                            id: cf_file.id.clone(),
                            version_number: cf_file.display_name.clone(),
                            file_name: file.file_name.clone(),
                            date_published: cf_file.file_date.clone(),
                        })
                    }),
                environment: file.metadata.as_ref().and_then(|metadata| {
                    env_by_version_id.get(metadata.version_id.as_str()).copied()
                }),
                owner: owner.or_else(|| {
                    curseforge_project.and_then(curseforge_content_item_owner)
                }),
                has_update: file.update_version_id.is_some(),
                update_version_id: file.update_version_id.clone(),
                date_added: modification_times[index].clone(),
                source_kind: file.source_kind,
                embedded_metadata: embedded_metadata.get(&file.hash).cloned(),
            }
        })
        .collect::<Vec<_>>();
    sort_content_items(&mut items);

    Ok(items)
}

struct ResolvedMetadata {
    projects: Vec<Project>,
    versions: Vec<Version>,
    versions_v3: Vec<VersionV3>,
    teams: Vec<Vec<TeamMember>>,
    organizations: Vec<Organization>,
}

async fn resolve_metadata(
    project_ids: &HashSet<String>,
    version_ids: &HashSet<String>,
    cache_behaviour: Option<CacheBehaviour>,
    pool: &SqlitePool,
    fetch_semaphore: &FetchSemaphore,
) -> crate::Result<ResolvedMetadata> {
    let project_id_refs =
        project_ids.iter().map(String::as_str).collect::<Vec<_>>();
    let version_id_refs =
        version_ids.iter().map(String::as_str).collect::<Vec<_>>();
    let (projects, versions, versions_v3) =
        if !project_ids.is_empty() || !version_ids.is_empty() {
            tokio::try_join!(
                async {
                    if project_ids.is_empty() {
                        Ok(Vec::new())
                    } else {
                        CachedEntry::get_project_many(
                            &project_id_refs,
                            cache_behaviour,
                            pool,
                            fetch_semaphore,
                        )
                        .await
                    }
                },
                async {
                    if version_ids.is_empty() {
                        Ok(Vec::new())
                    } else {
                        CachedEntry::get_version_many(
                            &version_id_refs,
                            cache_behaviour,
                            pool,
                            fetch_semaphore,
                        )
                        .await
                    }
                },
                async {
                    if version_ids.is_empty() {
                        Ok(Vec::new())
                    } else {
                        CachedEntry::get_version_v3_many(
                            &version_id_refs,
                            cache_behaviour,
                            pool,
                            fetch_semaphore,
                        )
                        .await
                    }
                }
            )?
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };
    let team_ids = projects
        .iter()
        .map(|project| project.team.clone())
        .collect::<HashSet<_>>();
    let org_ids = projects
        .iter()
        .filter_map(|project| project.organization.clone())
        .collect::<HashSet<_>>();
    let team_id_refs = team_ids.iter().map(String::as_str).collect::<Vec<_>>();
    let org_id_refs = org_ids.iter().map(String::as_str).collect::<Vec<_>>();
    let (teams, organizations) = if !team_ids.is_empty() || !org_ids.is_empty()
    {
        tokio::try_join!(
            async {
                if team_ids.is_empty() {
                    Ok(Vec::new())
                } else {
                    CachedEntry::get_team_many(
                        &team_id_refs,
                        cache_behaviour,
                        pool,
                        fetch_semaphore,
                    )
                    .await
                }
            },
            async {
                if org_ids.is_empty() {
                    Ok(Vec::new())
                } else {
                    CachedEntry::get_organization_many(
                        &org_id_refs,
                        cache_behaviour,
                        pool,
                        fetch_semaphore,
                    )
                    .await
                }
            }
        )?
    } else {
        (Vec::new(), Vec::new())
    };

    Ok(ResolvedMetadata {
        projects,
        versions,
        versions_v3,
        teams,
        organizations,
    })
}

fn resolve_environment(
    version_id: Option<&str>,
    versions: &[VersionV3],
) -> Option<VersionEnvironment> {
    let version_id = version_id?;
    versions
        .iter()
        .find(|version| version.id == version_id)
        .and_then(|version| version.environment)
}

fn resolve_owner(
    project: &Project,
    teams: &[Vec<TeamMember>],
    organizations: &[Organization],
) -> Option<ContentItemOwner> {
    if let Some(org_id) = &project.organization {
        organizations
            .iter()
            .find(|organization| &organization.id == org_id)
            .map(|organization| ContentItemOwner {
                id: organization.id.clone(),
                name: organization.name.clone(),
                avatar_url: organization.icon_url.clone(),
                owner_type: OwnerType::Organization,
                external_url: None,
            })
    } else {
        teams
            .iter()
            .find(|team| {
                team.first()
                    .is_some_and(|member| member.team_id == project.team)
            })
            .and_then(|team| team.iter().find(|member| member.is_owner))
            .map(|member| ContentItemOwner {
                id: member.user.id.clone(),
                name: member.user.username.clone(),
                avatar_url: member.user.avatar_url.clone(),
                owner_type: OwnerType::User,
                external_url: None,
            })
    }
}

fn content_item_project(project: &Project) -> ContentItemProject {
    ContentItemProject {
        id: project.id.clone(),
        slug: project.slug.clone(),
        title: project.title.clone(),
        icon_url: project.icon_url.clone(),
        license: project.license.clone(),
        categories: project.categories.clone(),
        additional_categories: project.additional_categories.clone(),
        external_url: None,
    }
}

/// Noctrinth's own: a CurseForge project in the shape a content row draws.
///
/// CurseForge publishes no licence with a project, and a row that claimed one
/// would be inventing it, so it is left saying exactly that.
fn curseforge_content_item_project(
    project: &crate::api::curseforge_metadata::CurseforgeProject,
) -> ContentItemProject {
    ContentItemProject {
        id: project.id.clone(),
        slug: project.slug.clone(),
        title: project.name.clone(),
        icon_url: project.icon_url.clone(),
        license: crate::state::License {
            id: "unknown".to_string(),
            name: "Unknown".to_string(),
            url: None,
        },
        categories: Vec::new(),
        additional_categories: Vec::new(),
        external_url: project.website_url.clone(),
    }
}

/// Noctrinth's own: the author CurseForge names, when it names one.
fn curseforge_content_item_owner(
    project: &crate::api::curseforge_metadata::CurseforgeProject,
) -> Option<ContentItemOwner> {
    let name = project.author_name.clone()?;
    Some(ContentItemOwner {
        // CurseForge's own member id, which routes nowhere in the app — the
        // link below is what actually opens. The name stands in for an author
        // CurseForge gave no id for.
        id: project.author_id.clone().unwrap_or_else(|| name.clone()),
        name,
        avatar_url: project.author_avatar_url.clone(),
        owner_type: OwnerType::User,
        external_url: project.author_url.clone(),
    })
}

fn file_metadata_from_entry_or_cache(
    entry: Option<&ContentEntry>,
    cached: Option<CachedFile>,
) -> Option<crate::state::FileMetadata> {
    let project_id = entry
        .and_then(|entry| entry.project_id.clone())
        .or_else(|| cached.as_ref().map(|file| file.project_id.clone()))?;
    let version_id = entry
        .and_then(|entry| entry.version_id.clone())
        .or_else(|| cached.as_ref().map(|file| file.version_id.clone()))?;

    Some(crate::state::FileMetadata {
        project_id,
        version_id,
    })
}

fn is_imported_modpack_scope(link: &InstanceLink) -> bool {
    matches!(link, InstanceLink::ImportedModpack { .. })
}

async fn linked_modpack_ids_for_instance(
    instance_id: &str,
    pool: &SqlitePool,
) -> crate::Result<Option<(String, String)>> {
    let link =
        sqlite::instance_rows::get_instance_link(instance_id, pool).await?;
    Ok(linked_modpack_ids(&link))
}

fn linked_modpack_ids(link: &InstanceLink) -> Option<(String, String)> {
    match link {
        InstanceLink::ModrinthModpack {
            project_id,
            version_id,
        } => Some((project_id.clone(), version_id.clone())),
        InstanceLink::ServerProjectModpack {
            content_project_id,
            content_version_id,
            ..
        } => Some((content_project_id.clone(), content_version_id.clone())),
        InstanceLink::ImportedModpack {
            project_id: Some(project_id),
            version_id: Some(version_id),
            ..
        } => Some((project_id.clone(), version_id.clone())),
        InstanceLink::SharedInstance {
            modpack_project_id: Some(project_id),
            modpack_version_id: Some(version_id),
        } => Some((project_id.clone(), version_id.clone())),
        _ => None,
    }
}

fn linked_modpack_source_kind(
    link: &InstanceLink,
) -> Option<ContentSourceKind> {
    match link {
        InstanceLink::ModrinthModpack { .. } => {
            Some(ContentSourceKind::ModrinthModpack)
        }
        InstanceLink::ServerProjectModpack { .. } => {
            Some(ContentSourceKind::ServerProject)
        }
        InstanceLink::SharedInstance {
            modpack_project_id: Some(_),
            modpack_version_id: Some(_),
        } => Some(ContentSourceKind::ModrinthModpack),
        _ => None,
    }
}

async fn linked_modpack_update(
    installed_version: &Version,
    preferred_update_channel: ReleaseChannel,
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
) -> crate::Result<Option<CachedFileUpdate>> {
    let Some(hash) = installed_version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| installed_version.files.first())
        .and_then(|file| file.hashes.get("sha1"))
    else {
        return Ok(None);
    };
    let channel = preferred_update_channel.least_stable(
        ReleaseChannel::from_version_type(&installed_version.version_type),
    );
    let key = format!("{hash}--{}-", channel.key());

    if matches!(
        cache_behaviour,
        Some(CacheBehaviour::MustRevalidate | CacheBehaviour::Bypass)
    ) {
        CachedEntry::get_file_update(
            &key,
            cache_behaviour,
            &state.pool,
            &state.api_semaphore,
        )
        .await
    } else {
        Ok(
            CachedEntry::get_cached_file_update_many(&[&key], &state.pool)
                .await?
                .into_iter()
                .next(),
        )
    }
}

pub(crate) async fn refresh_linked_modpack_update(
    instance_id: &str,
    state: &State,
) -> crate::Result<()> {
    let Some(instance) =
        sqlite::instance_rows::get_instance_by_id(instance_id, &state.pool)
            .await?
    else {
        return Ok(());
    };
    let Some((_, version_id)) =
        linked_modpack_ids_for_instance(instance_id, &state.pool).await?
    else {
        return Ok(());
    };
    let Some(version) = CachedEntry::get_version(
        &version_id,
        None,
        &state.pool,
        &state.api_semaphore,
    )
    .await?
    else {
        return Ok(());
    };
    linked_modpack_update(
        &version,
        instance.update_channel,
        Some(CacheBehaviour::Bypass),
        state,
    )
    .await?;
    Ok(())
}

#[derive(Clone, Debug)]
struct ModpackIdentifiers {
    hashes: HashSet<String>,
    project_ids: HashSet<String>,
}

impl ModpackIdentifiers {
    fn is_modpack_file(
        &self,
        hash: &str,
        file: Option<&CachedFile>,
        entry_project_id: Option<&str>,
    ) -> bool {
        self.hashes.contains(hash)
            || entry_project_id
                .is_some_and(|project_id| self.project_ids.contains(project_id))
            || file
                .is_some_and(|file| self.project_ids.contains(&file.project_id))
    }
}

async fn get_cached_modpack_identifiers(
    version_id: &str,
    pool: &SqlitePool,
) -> crate::Result<Option<ModpackIdentifiers>> {
    let Some(cached) = CachedEntry::get_modpack_files(version_id, pool).await?
    else {
        return Ok(None);
    };

    if cached.project_ids.is_empty() && cached.file_hashes.is_empty() {
        return Ok(None);
    }

    Ok(Some(ModpackIdentifiers {
        hashes: cached.file_hashes.into_iter().collect(),
        project_ids: cached.project_ids.into_iter().collect(),
    }))
}

async fn get_modpack_identifiers(
    version_id: &str,
    content_set: &ContentSet,
    state: &State,
    pool: &SqlitePool,
    fetch_semaphore: &FetchSemaphore,
) -> crate::Result<ModpackIdentifiers> {
    if let Some(cached) =
        CachedEntry::get_modpack_files(version_id, pool).await?
    {
        if !cached.project_ids.is_empty() {
            return Ok(ModpackIdentifiers {
                hashes: cached.file_hashes.into_iter().collect(),
                project_ids: cached.project_ids.into_iter().collect(),
            });
        }

        let hash_refs = cached
            .file_hashes
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let files =
            CachedEntry::get_file_many(&hash_refs, None, pool, fetch_semaphore)
                .await?;
        let project_ids = files
            .iter()
            .map(|file| file.project_id.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        CachedEntry::cache_modpack_files(
            version_id,
            cached.file_hashes.clone(),
            project_ids.clone(),
            cached.paths,
            pool,
        )
        .await?;

        return Ok(ModpackIdentifiers {
            hashes: cached.file_hashes.into_iter().collect(),
            project_ids: project_ids.into_iter().collect(),
        });
    }

    let version =
        CachedEntry::get_version(version_id, None, pool, fetch_semaphore)
            .await?
            .ok_or(ErrorKind::InputError(format!(
                "modpack version {version_id} not found"
            )))?;
    let primary_file = version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
        .ok_or(ErrorKind::InputError(format!(
            "no files found for modpack version {version_id}"
        )))?;
    let download_meta = DownloadMeta {
        reason: DownloadReason::Modpack,
        game_version: content_set.game_version.clone(),
        loader: content_set.loader.as_str().to_string(),
        dependent_on: Some(version_id.to_string()),
    };
    let mrpack_file = crate::util::fetch::fetch_content_file(
        state,
        &[&primary_file.url],
        primary_file.hashes.get("sha512").map(String::as_str),
        Some(u64::from(primary_file.size)),
        Some(&download_meta),
        None,
    )
    .await?;
    let mrpack_path = mrpack_file.path().to_path_buf();
    let cancel = tokio_util::sync::CancellationToken::new();
    let _cancel_guard = cancel.clone().drop_guard();
    let (hashes, project_ids) =
        tokio::task::spawn_blocking(move || -> crate::Result<_> {
            use std::io::{BufReader, Read};

            let mut archive = zip::ZipArchive::new(BufReader::new(
                std::fs::File::open(mrpack_path)?,
            ))
            .context(ErrorKind::InputError(
                "failed to read modpack zip".to_string(),
            ))?;
            let mut manifest_idx = None;
            for index in 0..archive.len() {
                if cancel.is_cancelled() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::Interrupted,
                        "modpack hashing cancelled",
                    )
                    .into());
                }
                if archive
                    .by_index_raw(index)?
                    .name()
                    .is_ok_and(|name| name == "modrinth.index.json")
                {
                    manifest_idx = Some(index);
                    break;
                }
            }
            let manifest_idx = manifest_idx.ok_or(ErrorKind::InputError(
                "no modrinth.index.json found in mrpack".to_string(),
            ))?;
            let mut manifest = String::new();
            archive
                .by_index(manifest_idx)?
                .read_to_string(&mut manifest)?;
            let pack: PackFormat = serde_json::from_str(&manifest)?;
            let mut hashes = pack
                .files
                .iter()
                .filter_map(|file| {
                    file.hashes.get(&PackFileHash::Sha1).cloned()
                })
                .collect::<Vec<_>>();
            let project_ids = pack
                .files
                .iter()
                .filter_map(|file| {
                    file.downloads.iter().find_map(|url| {
                        let parts = url.split('/').collect::<Vec<_>>();
                        let data_idx =
                            parts.iter().position(|part| *part == "data")?;
                        parts.get(data_idx + 1).map(|part| part.to_string())
                    })
                })
                .collect::<HashSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            let mut buffer = vec![0_u8; 256 * 1024];
            for index in 0..archive.len() {
                if cancel.is_cancelled() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::Interrupted,
                        "modpack hashing cancelled",
                    )
                    .into());
                }
                let is_override = {
                    let entry = archive.by_index_raw(index)?;
                    entry.name().is_ok_and(|filename| {
                        (filename.starts_with("overrides/")
                            || filename.starts_with("client-overrides/")
                            || filename.starts_with("server-overrides/"))
                            && !filename.ends_with('/')
                    })
                };
                if !is_override {
                    continue;
                }
                let mut reader = archive.by_index(index)?;
                let mut hasher = sha1_smol::Sha1::new();
                loop {
                    if cancel.is_cancelled() {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::Interrupted,
                            "modpack hashing cancelled",
                        )
                        .into());
                    }
                    let read = reader.read(&mut buffer)?;
                    if read == 0 {
                        break;
                    }
                    hasher.update(&buffer[..read]);
                }
                hashes.push(hasher.hexdigest());
            }
            Ok((hashes, project_ids))
        })
        .await??;

    CachedEntry::cache_modpack_files(
        version_id,
        hashes.clone(),
        project_ids.clone(),
        Vec::new(),
        pool,
    )
    .await?;

    Ok(ModpackIdentifiers {
        hashes: hashes.into_iter().collect(),
        project_ids: project_ids.into_iter().collect(),
    })
}

fn project_type_from_api_name(project_type: &str) -> ProjectType {
    ProjectType::from_name(project_type).unwrap_or(ProjectType::Mod)
}

fn sort_content_items(items: &mut [ContentItem]) {
    items.sort_by(|left, right| {
        let left_name = left
            .project
            .as_ref()
            .map(|project| project.title.as_str())
            .unwrap_or(&left.file_name);
        let right_name = right
            .project
            .as_ref()
            .map(|project| project.title.as_str())
            .unwrap_or(&right.file_name);

        left_name
            .to_lowercase()
            .cmp(&right_name.to_lowercase())
            .then_with(|| left.file_name.cmp(&right.file_name))
    });
}
