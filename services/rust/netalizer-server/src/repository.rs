use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

use crate::auth::AuthenticatedToken;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./database/migrations");

#[derive(Clone)]
pub struct Repository {
    pool: PgPool,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbUser {
    pub id: Uuid,
    pub external_subject: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbCapture {
    pub id: Uuid,
    pub owner_subject: String,
    pub owner_display_name: Option<String>,
    pub file_name: String,
    pub content_type: Option<String>,
    pub file_size: i64,
    pub checksum_sha256: String,
    pub s3_key: String,
    pub uploaded_at: DateTime<Utc>,
    pub total_message_count: i64,
    pub decoded_sector_count: i32,
    pub capture_kind: String,
    pub effective_permission: String,
    pub fleet_id: Option<Uuid>,
    pub fleet_name: Option<String>,
    pub vehicle_id: Option<Uuid>,
    pub vehicle_name: Option<String>,
    pub platform_id: Option<Uuid>,
    pub platform_name: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbCaptureDecodeSector {
    pub message_start_index: i64,
    pub message_count: i32,
    pub s3_key: String,
    pub protocol_counts_json: String,
}

#[derive(Debug, Clone)]
pub struct CaptureDecodeSectorWrite {
    pub sector_index: i32,
    pub message_start_index: i64,
    pub message_count: i32,
    pub s3_key: String,
    pub protocol_names: Vec<String>,
    pub protocol_counts_json: String,
    pub search_text: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbGroupMembership {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub membership_role: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbGroupMember {
    pub subject: String,
    pub email: Option<String>,
    pub preferred_username: Option<String>,
    pub display_name: Option<String>,
    pub role: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbCaptureGroupGrant {
    pub capture_id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub permission: String,
    pub granted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbProtocolDatabase {
    pub id: Uuid,
    pub owner_subject: String,
    pub owner_display_name: Option<String>,
    pub name: String,
    pub file_name: String,
    pub content_type: Option<String>,
    pub file_size: i64,
    pub checksum_sha256: String,
    pub s3_key: String,
    pub file_kind: String,
    pub platform_id: Uuid,
    pub platform_name: Option<String>,
    pub platform_version_id: Uuid,
    pub platform_version_number: i32,
    pub platform_version_label: Option<String>,
    pub uploaded_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbVehiclePlatformVersion {
    pub id: Uuid,
    pub vehicle_platform_id: Uuid,
    pub version_number: i32,
    pub label: Option<String>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbGlobalProtocol {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub file_kind: String,
    pub file_size: i64,
    pub content_type: Option<String>,
    pub checksum_sha256: String,
    pub s3_key: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbScopedUserAccess {
    pub subject: String,
    pub email: Option<String>,
    pub preferred_username: Option<String>,
    pub display_name: Option<String>,
    pub can_view: bool,
    pub can_create: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub granted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbScopedTeamAccess {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub can_view: bool,
    pub can_create: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub granted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub struct ScopedAccessPolicy {
    pub can_view: bool,
    pub can_create: bool,
    pub can_edit: bool,
    pub can_delete: bool,
}

impl ScopedAccessPolicy {
    pub fn normalized(self) -> Self {
        Self {
            can_view: self.can_view || self.can_create || self.can_edit || self.can_delete,
            can_create: self.can_create,
            can_edit: self.can_edit,
            can_delete: self.can_delete,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct DbFleet {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbVehicle {
    pub id: Uuid,
    pub fleet_id: Uuid,
    pub platform_id: Uuid,
    pub platform_version_id: Option<Uuid>,
    pub platform_version_number: Option<i32>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DbVehiclePlatform {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Persistent record for a Netalizer Device. The `agent_id` field is the
/// stable string identifier the device's agent publishes on NATS subjects
/// (e.g. `lab-pi-1` in `netalizer.device.lab-pi-1.bus.…`).
#[derive(Debug, Clone, FromRow)]
pub struct DbDevice {
    pub id: Uuid,
    /// Hydrated by `sqlx::FromRow` for ownership checks in joins; not read
    /// directly from Rust today.
    #[allow(dead_code)]
    pub owner_user_id: Uuid,
    pub agent_id: String,
    pub name: String,
    pub description: Option<String>,
    pub vehicle_id: Option<Uuid>,
    pub vehicle_name: Option<String>,
    pub fleet_id: Option<Uuid>,
    pub fleet_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Repository {
    pub async fn connect(database_url: &str) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .connect(database_url)
            .await
            .with_context(|| format!("Failed to connect to Postgres {database_url}"))?;

        MIGRATOR
            .run(&pool)
            .await
            .context("Failed to run database migrations")?;

        Ok(Self { pool })
    }

    pub async fn ensure_user(&self, principal: &AuthenticatedToken) -> Result<DbUser> {
        let user = sqlx::query_as::<_, DbUser>(
            r#"
            INSERT INTO app_user (external_subject, email, preferred_username, display_name)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (external_subject)
            DO UPDATE SET
                email = COALESCE(EXCLUDED.email, app_user.email),
                preferred_username = COALESCE(EXCLUDED.preferred_username, app_user.preferred_username),
                display_name = COALESCE(EXCLUDED.display_name, app_user.display_name),
                updated_at = now()
            RETURNING id, external_subject
            "#,
        )
        .bind(&principal.subject)
        .bind(&principal.email)
        .bind(&principal.preferred_username)
        .bind(&principal.display_name)
        .fetch_one(&self.pool)
        .await?;

        Ok(user)
    }

    pub async fn create_group(
        &self,
        owner_user_id: Uuid,
        name: &str,
        slug: &str,
        description: Option<&str>,
    ) -> Result<DbGroupMembership> {
        let mut tx = self.pool.begin().await?;

        let group_id = sqlx::query_scalar::<_, Uuid>(
            r#"
            INSERT INTO capture_group (name, slug, description, owner_user_id)
            VALUES ($1, $2, $3, $4)
            RETURNING id
            "#,
        )
        .bind(name)
        .bind(slug)
        .bind(description)
        .bind(owner_user_id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO capture_group_member (group_id, user_id, role)
            VALUES ($1, $2, 'owner')
            ON CONFLICT (group_id, user_id) DO UPDATE SET role = EXCLUDED.role
            "#,
        )
        .bind(group_id)
        .bind(owner_user_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        self.group_membership(group_id, owner_user_id)
            .await?
            .context("Created group membership was not found")
    }

    pub async fn list_groups_for_user(&self, user_id: Uuid) -> Result<Vec<DbGroupMembership>> {
        let groups = sqlx::query_as::<_, DbGroupMembership>(
            r#"
            SELECT
                g.id,
                g.name,
                g.slug,
                g.description,
                gm.role AS membership_role,
                g.created_at
            FROM capture_group g
            JOIN capture_group_member gm ON gm.group_id = g.id
            WHERE gm.user_id = $1
            ORDER BY g.created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(groups)
    }

    pub async fn list_group_members(&self, group_id: Uuid) -> Result<Vec<DbGroupMember>> {
        let members = sqlx::query_as::<_, DbGroupMember>(
            r#"
            SELECT
                u.external_subject AS subject,
                u.email,
                u.preferred_username,
                u.display_name,
                gm.role
            FROM capture_group_member gm
            JOIN app_user u ON u.id = gm.user_id
            WHERE gm.group_id = $1
            ORDER BY gm.created_at ASC
            "#,
        )
        .bind(group_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(members)
    }

    pub async fn user_can_manage_group(&self, group_id: Uuid, user_id: Uuid) -> Result<bool> {
        let count = sqlx::query_scalar::<_, i64>(
            r#"
            SELECT COUNT(*)
            FROM capture_group_member
            WHERE group_id = $1 AND user_id = $2 AND role IN ('owner', 'admin')
            "#,
        )
        .bind(group_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(count > 0)
    }

    pub async fn add_group_member(&self, group_id: Uuid, user_id: Uuid, role: &str) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO capture_group_member (group_id, user_id, role)
            VALUES ($1, $2, $3)
            ON CONFLICT (group_id, user_id)
            DO UPDATE SET role = EXCLUDED.role
            "#,
        )
        .bind(group_id)
        .bind(user_id)
        .bind(role)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn create_fleet(
        &self,
        owner_user_id: Uuid,
        name: &str,
        slug: &str,
        description: Option<&str>,
    ) -> Result<DbFleet> {
        let fleet = sqlx::query_as::<_, DbFleet>(
            r#"
            INSERT INTO fleet (owner_user_id, name, slug, description)
            VALUES ($1, $2, $3, $4)
            RETURNING id, name, slug, description, created_at
            "#,
        )
        .bind(owner_user_id)
        .bind(name)
        .bind(slug)
        .bind(description)
        .fetch_one(&self.pool)
        .await?;

        Ok(fleet)
    }

    pub async fn list_fleets_for_user(&self, user_id: Uuid) -> Result<Vec<DbFleet>> {
        let fleets = sqlx::query_as::<_, DbFleet>(
            r#"
            SELECT id, name, slug, description, created_at
            FROM fleet
            WHERE owner_user_id = $1
                OR EXISTS (
                    SELECT 1
                    FROM fleet_user_grant fug
                    WHERE fug.fleet_id = fleet.id AND fug.user_id = $1 AND fug.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM fleet_team_grant ftg
                    JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                    WHERE ftg.fleet_id = fleet.id AND cgm.user_id = $1 AND ftg.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM vehicle_user_grant vug
                    JOIN vehicle v ON v.id = vug.vehicle_id
                    WHERE v.fleet_id = fleet.id AND vug.user_id = $1 AND vug.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM vehicle_team_grant vtg
                    JOIN capture_group_member cgm ON cgm.group_id = vtg.team_id
                    JOIN vehicle v ON v.id = vtg.vehicle_id
                    WHERE v.fleet_id = fleet.id AND cgm.user_id = $1 AND vtg.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM vehicle v
                    WHERE v.fleet_id = fleet.id AND v.owner_user_id = $1
                )
            ORDER BY created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(fleets)
    }

    pub async fn user_can_write_fleet(&self, fleet_id: Uuid, user_id: Uuid) -> Result<bool> {
        let can_write = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM fleet f
                WHERE f.id = $1
                    AND (
                        f.owner_user_id = $2
                        OR EXISTS (
                            SELECT 1
                            FROM fleet_user_grant fug
                            WHERE fug.fleet_id = f.id
                                AND fug.user_id = $2
                                AND (fug.can_create OR fug.can_edit)
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM fleet_team_grant ftg
                            JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                            WHERE ftg.fleet_id = f.id
                                AND cgm.user_id = $2
                                AND (ftg.can_create OR ftg.can_edit)
                        )
                    )
            )
            "#,
        )
        .bind(fleet_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(can_write)
    }

    pub async fn user_can_manage_fleet(&self, fleet_id: Uuid, user_id: Uuid) -> Result<bool> {
        let can_manage = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM fleet f
                WHERE f.id = $1
                    AND (
                        f.owner_user_id = $2
                        OR EXISTS (
                            SELECT 1
                            FROM fleet_user_grant fug
                            WHERE fug.fleet_id = f.id AND fug.user_id = $2 AND fug.can_delete
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM fleet_team_grant ftg
                            JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                            WHERE ftg.fleet_id = f.id AND cgm.user_id = $2 AND ftg.can_delete
                        )
                    )
            )
            "#,
        )
        .bind(fleet_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(can_manage)
    }

    pub async fn create_vehicle(
        &self,
        owner_user_id: Uuid,
        fleet_id: Uuid,
        platform_id: Uuid,
        platform_version_id: Option<Uuid>,
        name: &str,
        slug: &str,
        description: Option<&str>,
    ) -> Result<DbVehicle> {
        let vehicle = sqlx::query_as::<_, DbVehicle>(
            r#"
            WITH inserted AS (
                INSERT INTO vehicle (
                    owner_user_id, fleet_id, platform_id, platform_version_id,
                    name, slug, description
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                RETURNING id, fleet_id, platform_id, platform_version_id,
                    name, slug, description, created_at
            )
            SELECT
                i.id,
                i.fleet_id,
                i.platform_id,
                i.platform_version_id,
                vpv.version_number AS platform_version_number,
                i.name,
                i.slug,
                i.description,
                i.created_at
            FROM inserted i
            LEFT JOIN vehicle_platform_version vpv ON vpv.id = i.platform_version_id
            "#,
        )
        .bind(owner_user_id)
        .bind(fleet_id)
        .bind(platform_id)
        .bind(platform_version_id)
        .bind(name)
        .bind(slug)
        .bind(description)
        .fetch_one(&self.pool)
        .await?;

        Ok(vehicle)
    }

    pub async fn list_vehicles_for_user(&self, user_id: Uuid) -> Result<Vec<DbVehicle>> {
        let vehicles = sqlx::query_as::<_, DbVehicle>(
            r#"
            SELECT
                v.id,
                v.fleet_id,
                v.platform_id,
                v.platform_version_id,
                vpv.version_number AS platform_version_number,
                v.name,
                v.slug,
                v.description,
                v.created_at
            FROM vehicle v
            JOIN fleet f ON f.id = v.fleet_id
            LEFT JOIN vehicle_platform_version vpv ON vpv.id = v.platform_version_id
            WHERE v.owner_user_id = $1
                OR f.owner_user_id = $1
                OR EXISTS (
                    SELECT 1
                    FROM vehicle_user_grant vug
                    WHERE vug.vehicle_id = v.id AND vug.user_id = $1 AND vug.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM vehicle_team_grant vtg
                    JOIN capture_group_member cgm ON cgm.group_id = vtg.team_id
                    WHERE vtg.vehicle_id = v.id AND cgm.user_id = $1 AND vtg.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM fleet_user_grant fug
                    WHERE fug.fleet_id = v.fleet_id AND fug.user_id = $1 AND fug.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM fleet_team_grant ftg
                    JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                    WHERE ftg.fleet_id = v.fleet_id AND cgm.user_id = $1 AND ftg.can_view
                )
            ORDER BY v.created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(vehicles)
    }

    pub async fn user_can_write_vehicle(&self, vehicle_id: Uuid, user_id: Uuid) -> Result<bool> {
        let can_write = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM vehicle v
                JOIN fleet f ON f.id = v.fleet_id
                WHERE v.id = $1
                    AND (
                        v.owner_user_id = $2
                        OR f.owner_user_id = $2
                        OR EXISTS (
                            SELECT 1
                            FROM vehicle_user_grant vug
                            WHERE vug.vehicle_id = v.id
                                AND vug.user_id = $2
                                AND (vug.can_create OR vug.can_edit)
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM vehicle_team_grant vtg
                            JOIN capture_group_member cgm ON cgm.group_id = vtg.team_id
                            WHERE vtg.vehicle_id = v.id
                                AND cgm.user_id = $2
                                AND (vtg.can_create OR vtg.can_edit)
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM fleet_user_grant fug
                            WHERE fug.fleet_id = v.fleet_id
                                AND fug.user_id = $2
                                AND (fug.can_create OR fug.can_edit)
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM fleet_team_grant ftg
                            JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                            WHERE ftg.fleet_id = v.fleet_id
                                AND cgm.user_id = $2
                                AND (ftg.can_create OR ftg.can_edit)
                        )
                    )
            )
            "#,
        )
        .bind(vehicle_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(can_write)
    }

    pub async fn user_can_manage_vehicle(&self, vehicle_id: Uuid, user_id: Uuid) -> Result<bool> {
        let can_manage = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM vehicle v
                JOIN fleet f ON f.id = v.fleet_id
                WHERE v.id = $1
                    AND (
                        v.owner_user_id = $2
                        OR f.owner_user_id = $2
                        OR EXISTS (
                            SELECT 1
                            FROM vehicle_user_grant vug
                            WHERE vug.vehicle_id = v.id AND vug.user_id = $2 AND vug.can_delete
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM vehicle_team_grant vtg
                            JOIN capture_group_member cgm ON cgm.group_id = vtg.team_id
                            WHERE vtg.vehicle_id = v.id AND cgm.user_id = $2 AND vtg.can_delete
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM fleet_user_grant fug
                            WHERE fug.fleet_id = v.fleet_id AND fug.user_id = $2 AND fug.can_delete
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM fleet_team_grant ftg
                            JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                            WHERE ftg.fleet_id = v.fleet_id AND cgm.user_id = $2 AND ftg.can_delete
                        )
                    )
            )
            "#,
        )
        .bind(vehicle_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(can_manage)
    }

    pub async fn create_vehicle_platform(
        &self,
        owner_user_id: Uuid,
        name: &str,
        slug: &str,
        description: Option<&str>,
    ) -> Result<DbVehiclePlatform> {
        let mut tx = self.pool.begin().await?;
        let vehicle_platform = sqlx::query_as::<_, DbVehiclePlatform>(
            r#"
            INSERT INTO vehicle_platform (owner_user_id, name, slug, description)
            VALUES ($1, $2, $3, $4)
            RETURNING id, name, slug, description, created_at
            "#,
        )
        .bind(owner_user_id)
        .bind(name)
        .bind(slug)
        .bind(description)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO vehicle_platform_version (
                vehicle_platform_id, version_number, label, created_by_user_id
            )
            VALUES ($1, 1, 'Initial', $2)
            "#,
        )
        .bind(vehicle_platform.id)
        .bind(owner_user_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(vehicle_platform)
    }

    pub async fn list_platform_versions(
        &self,
        platform_id: Uuid,
    ) -> Result<Vec<DbVehiclePlatformVersion>> {
        let versions = sqlx::query_as::<_, DbVehiclePlatformVersion>(
            r#"
            SELECT id, vehicle_platform_id, version_number, label, notes, created_at
            FROM vehicle_platform_version
            WHERE vehicle_platform_id = $1
            ORDER BY version_number DESC
            "#,
        )
        .bind(platform_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(versions)
    }

    pub async fn get_latest_platform_version(
        &self,
        platform_id: Uuid,
    ) -> Result<Option<DbVehiclePlatformVersion>> {
        let version = sqlx::query_as::<_, DbVehiclePlatformVersion>(
            r#"
            SELECT id, vehicle_platform_id, version_number, label, notes, created_at
            FROM vehicle_platform_version
            WHERE vehicle_platform_id = $1
            ORDER BY version_number DESC
            LIMIT 1
            "#,
        )
        .bind(platform_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(version)
    }

    pub async fn create_platform_version(
        &self,
        platform_id: Uuid,
        label: Option<&str>,
        notes: Option<&str>,
        created_by_user_id: Uuid,
    ) -> Result<DbVehiclePlatformVersion> {
        let version = sqlx::query_as::<_, DbVehiclePlatformVersion>(
            r#"
            INSERT INTO vehicle_platform_version (
                vehicle_platform_id, version_number, label, notes, created_by_user_id
            )
            VALUES (
                $1,
                COALESCE(
                    (SELECT MAX(version_number) FROM vehicle_platform_version
                        WHERE vehicle_platform_id = $1),
                    0
                ) + 1,
                $2,
                $3,
                $4
            )
            RETURNING id, vehicle_platform_id, version_number, label, notes, created_at
            "#,
        )
        .bind(platform_id)
        .bind(label)
        .bind(notes)
        .bind(created_by_user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(version)
    }

    pub async fn update_platform_version(
        &self,
        platform_id: Uuid,
        version_id: Uuid,
        label: Option<&str>,
        notes: Option<&str>,
    ) -> Result<Option<DbVehiclePlatformVersion>> {
        let version = sqlx::query_as::<_, DbVehiclePlatformVersion>(
            r#"
            UPDATE vehicle_platform_version
            SET label = $3, notes = $4
            WHERE id = $2 AND vehicle_platform_id = $1
            RETURNING id, vehicle_platform_id, version_number, label, notes, created_at
            "#,
        )
        .bind(platform_id)
        .bind(version_id)
        .bind(label)
        .bind(notes)
        .fetch_optional(&self.pool)
        .await?;
        Ok(version)
    }

    pub async fn list_global_protocols(&self) -> Result<Vec<DbGlobalProtocol>> {
        let rows = sqlx::query_as::<_, DbGlobalProtocol>(
            r#"
            SELECT id, name, slug, file_kind, file_size, content_type,
                checksum_sha256, storage_key AS s3_key, created_at
            FROM global_protocol
            ORDER BY created_at DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_global_protocol(&self, id: Uuid) -> Result<Option<DbGlobalProtocol>> {
        let row = sqlx::query_as::<_, DbGlobalProtocol>(
            r#"
            SELECT id, name, slug, file_kind, file_size, content_type,
                checksum_sha256, storage_key AS s3_key, created_at
            FROM global_protocol
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_global_protocol(
        &self,
        name: &str,
        slug: &str,
        file_kind: &str,
        file_size: i64,
        content_type: Option<&str>,
        checksum_sha256: &str,
        storage_key: &str,
        created_by_user_id: Uuid,
    ) -> Result<DbGlobalProtocol> {
        let row = sqlx::query_as::<_, DbGlobalProtocol>(
            r#"
            INSERT INTO global_protocol (
                name, slug, file_kind, file_size, content_type,
                checksum_sha256, storage_key, created_by_user_id
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id, name, slug, file_kind, file_size, content_type,
                checksum_sha256, storage_key AS s3_key, created_at
            "#,
        )
        .bind(name)
        .bind(slug)
        .bind(file_kind)
        .bind(file_size)
        .bind(content_type)
        .bind(checksum_sha256)
        .bind(storage_key)
        .bind(created_by_user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(row)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_global_protocol(
        &self,
        id: Uuid,
        name: &str,
        slug: &str,
        file_kind: &str,
        file_size: i64,
        content_type: Option<&str>,
        checksum_sha256: &str,
    ) -> Result<Option<DbGlobalProtocol>> {
        let row = sqlx::query_as::<_, DbGlobalProtocol>(
            r#"
            UPDATE global_protocol
            SET name = $2,
                slug = $3,
                file_kind = $4,
                file_size = $5,
                content_type = $6,
                checksum_sha256 = $7
            WHERE id = $1
            RETURNING id, name, slug, file_kind, file_size, content_type,
                checksum_sha256, storage_key AS s3_key, created_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(slug)
        .bind(file_kind)
        .bind(file_size)
        .bind(content_type)
        .bind(checksum_sha256)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    pub async fn delete_global_protocol(&self, id: Uuid) -> Result<Option<DbGlobalProtocol>> {
        let row = sqlx::query_as::<_, DbGlobalProtocol>(
            r#"
            DELETE FROM global_protocol
            WHERE id = $1
            RETURNING id, name, slug, file_kind, file_size, content_type,
                checksum_sha256, storage_key AS s3_key, created_at
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    pub async fn global_protocol_slug_exists(&self, slug: &str) -> Result<bool> {
        let exists: (bool,) =
            sqlx::query_as("SELECT EXISTS(SELECT 1 FROM global_protocol WHERE slug = $1)")
                .bind(slug)
                .fetch_one(&self.pool)
                .await?;
        Ok(exists.0)
    }

    pub async fn global_protocol_slug_exists_other(&self, id: Uuid, slug: &str) -> Result<bool> {
        let exists: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM global_protocol WHERE slug = $1 AND id <> $2)",
        )
        .bind(slug)
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        Ok(exists.0)
    }

    pub async fn list_vehicle_platforms_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<DbVehiclePlatform>> {
        let vehicle_platforms = sqlx::query_as::<_, DbVehiclePlatform>(
            r#"
            SELECT id, name, slug, description, created_at
            FROM vehicle_platform vt
            WHERE owner_user_id = $1
                OR EXISTS (
                    SELECT 1
                    FROM vehicle_platform_user_grant vtug
                    WHERE vtug.vehicle_platform_id = vt.id AND vtug.user_id = $1 AND vtug.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM vehicle_platform_team_grant vttg
                    JOIN capture_group_member cgm ON cgm.group_id = vttg.team_id
                    WHERE vttg.vehicle_platform_id = vt.id AND cgm.user_id = $1 AND vttg.can_view
                )
            ORDER BY created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(vehicle_platforms)
    }

    pub async fn get_vehicle_platform(
        &self,
        platform_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<DbVehiclePlatform>> {
        let vehicle_platform = sqlx::query_as::<_, DbVehiclePlatform>(
            r#"
            SELECT id, name, slug, description, created_at
            FROM vehicle_platform vt
            WHERE vt.id = $1
                AND (
                    vt.owner_user_id = $2
                    OR EXISTS (
                        SELECT 1
                        FROM vehicle_platform_user_grant vtug
                        WHERE vtug.vehicle_platform_id = vt.id AND vtug.user_id = $2 AND vtug.can_view
                    )
                    OR EXISTS (
                        SELECT 1
                        FROM vehicle_platform_team_grant vttg
                        JOIN capture_group_member cgm ON cgm.group_id = vttg.team_id
                        WHERE vttg.vehicle_platform_id = vt.id AND cgm.user_id = $2 AND vttg.can_view
                    )
                )
            "#,
        )
        .bind(platform_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(vehicle_platform)
    }

    pub async fn user_can_write_vehicle_platform(
        &self,
        platform_id: Uuid,
        user_id: Uuid,
    ) -> Result<bool> {
        let can_write = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM vehicle_platform vt
                WHERE vt.id = $1
                    AND (
                        vt.owner_user_id = $2
                        OR EXISTS (
                            SELECT 1
                            FROM vehicle_platform_user_grant vtug
                            WHERE vtug.vehicle_platform_id = vt.id
                                AND vtug.user_id = $2
                                AND (vtug.can_create OR vtug.can_edit)
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM vehicle_platform_team_grant vttg
                            JOIN capture_group_member cgm ON cgm.group_id = vttg.team_id
                            WHERE vttg.vehicle_platform_id = vt.id
                                AND cgm.user_id = $2
                                AND (vttg.can_create OR vttg.can_edit)
                        )
                    )
            )
            "#,
        )
        .bind(platform_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(can_write)
    }

    pub async fn user_can_manage_vehicle_platform(
        &self,
        platform_id: Uuid,
        user_id: Uuid,
    ) -> Result<bool> {
        let can_manage = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM vehicle_platform vt
                WHERE vt.id = $1
                    AND (
                        vt.owner_user_id = $2
                        OR EXISTS (
                            SELECT 1
                            FROM vehicle_platform_user_grant vtug
                            WHERE vtug.vehicle_platform_id = vt.id AND vtug.user_id = $2 AND vtug.can_delete
                        )
                        OR EXISTS (
                            SELECT 1
                            FROM vehicle_platform_team_grant vttg
                            JOIN capture_group_member cgm ON cgm.group_id = vttg.team_id
                            WHERE vttg.vehicle_platform_id = vt.id AND cgm.user_id = $2 AND vttg.can_delete
                        )
                    )
            )
            "#,
        )
        .bind(platform_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(can_manage)
    }

    pub async fn list_vehicle_platform_user_access(
        &self,
        platform_id: Uuid,
    ) -> Result<Vec<DbScopedUserAccess>> {
        let grants = sqlx::query_as::<_, DbScopedUserAccess>(
            r#"
            SELECT
                u.external_subject AS subject,
                u.email,
                u.preferred_username,
                u.display_name,
                vtug.can_view,
                vtug.can_create,
                vtug.can_edit,
                vtug.can_delete,
                vtug.updated_at AS granted_at
            FROM vehicle_platform_user_grant vtug
            JOIN app_user u ON u.id = vtug.user_id
            WHERE vtug.vehicle_platform_id = $1
            ORDER BY u.display_name NULLS LAST, u.preferred_username NULLS LAST, u.external_subject ASC
            "#,
        )
        .bind(platform_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(grants)
    }

    pub async fn grant_vehicle_platform_user_access(
        &self,
        platform_id: Uuid,
        user_id: Uuid,
        granted_by_user_id: Uuid,
        permissions: ScopedAccessPolicy,
    ) -> Result<()> {
        let permissions = permissions.normalized();
        sqlx::query(
            r#"
            INSERT INTO vehicle_platform_user_grant (
                vehicle_platform_id,
                user_id,
                granted_by_user_id,
                can_view,
                can_create,
                can_edit,
                can_delete
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (vehicle_platform_id, user_id)
            DO UPDATE SET
                granted_by_user_id = EXCLUDED.granted_by_user_id,
                can_view = EXCLUDED.can_view,
                can_create = EXCLUDED.can_create,
                can_edit = EXCLUDED.can_edit,
                can_delete = EXCLUDED.can_delete,
                updated_at = now()
            "#,
        )
        .bind(platform_id)
        .bind(user_id)
        .bind(granted_by_user_id)
        .bind(permissions.can_view)
        .bind(permissions.can_create)
        .bind(permissions.can_edit)
        .bind(permissions.can_delete)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn list_vehicle_platform_team_access(
        &self,
        platform_id: Uuid,
    ) -> Result<Vec<DbScopedTeamAccess>> {
        let grants = sqlx::query_as::<_, DbScopedTeamAccess>(
            r#"
            SELECT
                g.id,
                g.name,
                g.slug,
                g.description,
                vttg.can_view,
                vttg.can_create,
                vttg.can_edit,
                vttg.can_delete,
                vttg.updated_at AS granted_at
            FROM vehicle_platform_team_grant vttg
            JOIN capture_group g ON g.id = vttg.team_id
            WHERE vttg.vehicle_platform_id = $1
            ORDER BY g.name ASC, g.slug ASC
            "#,
        )
        .bind(platform_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(grants)
    }

    pub async fn grant_vehicle_platform_team_access(
        &self,
        platform_id: Uuid,
        team_id: Uuid,
        granted_by_user_id: Uuid,
        permissions: ScopedAccessPolicy,
    ) -> Result<()> {
        let permissions = permissions.normalized();
        sqlx::query(
            r#"
            INSERT INTO vehicle_platform_team_grant (
                vehicle_platform_id,
                team_id,
                granted_by_user_id,
                can_view,
                can_create,
                can_edit,
                can_delete
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (vehicle_platform_id, team_id)
            DO UPDATE SET
                granted_by_user_id = EXCLUDED.granted_by_user_id,
                can_view = EXCLUDED.can_view,
                can_create = EXCLUDED.can_create,
                can_edit = EXCLUDED.can_edit,
                can_delete = EXCLUDED.can_delete,
                updated_at = now()
            "#,
        )
        .bind(platform_id)
        .bind(team_id)
        .bind(granted_by_user_id)
        .bind(permissions.can_view)
        .bind(permissions.can_create)
        .bind(permissions.can_edit)
        .bind(permissions.can_delete)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn list_fleet_user_access(&self, fleet_id: Uuid) -> Result<Vec<DbScopedUserAccess>> {
        let grants = sqlx::query_as::<_, DbScopedUserAccess>(
            r#"
            SELECT
                u.external_subject AS subject,
                u.email,
                u.preferred_username,
                u.display_name,
                fug.can_view,
                fug.can_create,
                fug.can_edit,
                fug.can_delete,
                fug.updated_at AS granted_at
            FROM fleet_user_grant fug
            JOIN app_user u ON u.id = fug.user_id
            WHERE fug.fleet_id = $1
            ORDER BY u.display_name NULLS LAST, u.preferred_username NULLS LAST, u.external_subject ASC
            "#,
        )
        .bind(fleet_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(grants)
    }

    pub async fn grant_fleet_user_access(
        &self,
        fleet_id: Uuid,
        user_id: Uuid,
        granted_by_user_id: Uuid,
        permissions: ScopedAccessPolicy,
    ) -> Result<()> {
        let permissions = permissions.normalized();
        sqlx::query(
            r#"
            INSERT INTO fleet_user_grant (
                fleet_id,
                user_id,
                granted_by_user_id,
                can_view,
                can_create,
                can_edit,
                can_delete
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (fleet_id, user_id)
            DO UPDATE SET
                granted_by_user_id = EXCLUDED.granted_by_user_id,
                can_view = EXCLUDED.can_view,
                can_create = EXCLUDED.can_create,
                can_edit = EXCLUDED.can_edit,
                can_delete = EXCLUDED.can_delete,
                updated_at = now()
            "#,
        )
        .bind(fleet_id)
        .bind(user_id)
        .bind(granted_by_user_id)
        .bind(permissions.can_view)
        .bind(permissions.can_create)
        .bind(permissions.can_edit)
        .bind(permissions.can_delete)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn list_fleet_team_access(&self, fleet_id: Uuid) -> Result<Vec<DbScopedTeamAccess>> {
        let grants = sqlx::query_as::<_, DbScopedTeamAccess>(
            r#"
            SELECT
                g.id,
                g.name,
                g.slug,
                g.description,
                ftg.can_view,
                ftg.can_create,
                ftg.can_edit,
                ftg.can_delete,
                ftg.updated_at AS granted_at
            FROM fleet_team_grant ftg
            JOIN capture_group g ON g.id = ftg.team_id
            WHERE ftg.fleet_id = $1
            ORDER BY g.name ASC, g.slug ASC
            "#,
        )
        .bind(fleet_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(grants)
    }

    pub async fn grant_fleet_team_access(
        &self,
        fleet_id: Uuid,
        team_id: Uuid,
        granted_by_user_id: Uuid,
        permissions: ScopedAccessPolicy,
    ) -> Result<()> {
        let permissions = permissions.normalized();
        sqlx::query(
            r#"
            INSERT INTO fleet_team_grant (
                fleet_id,
                team_id,
                granted_by_user_id,
                can_view,
                can_create,
                can_edit,
                can_delete
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (fleet_id, team_id)
            DO UPDATE SET
                granted_by_user_id = EXCLUDED.granted_by_user_id,
                can_view = EXCLUDED.can_view,
                can_create = EXCLUDED.can_create,
                can_edit = EXCLUDED.can_edit,
                can_delete = EXCLUDED.can_delete,
                updated_at = now()
            "#,
        )
        .bind(fleet_id)
        .bind(team_id)
        .bind(granted_by_user_id)
        .bind(permissions.can_view)
        .bind(permissions.can_create)
        .bind(permissions.can_edit)
        .bind(permissions.can_delete)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn list_vehicle_user_access(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Vec<DbScopedUserAccess>> {
        let grants = sqlx::query_as::<_, DbScopedUserAccess>(
            r#"
            SELECT
                u.external_subject AS subject,
                u.email,
                u.preferred_username,
                u.display_name,
                vug.can_view,
                vug.can_create,
                vug.can_edit,
                vug.can_delete,
                vug.updated_at AS granted_at
            FROM vehicle_user_grant vug
            JOIN app_user u ON u.id = vug.user_id
            WHERE vug.vehicle_id = $1
            ORDER BY u.display_name NULLS LAST, u.preferred_username NULLS LAST, u.external_subject ASC
            "#,
        )
        .bind(vehicle_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(grants)
    }

    pub async fn grant_vehicle_user_access(
        &self,
        vehicle_id: Uuid,
        user_id: Uuid,
        granted_by_user_id: Uuid,
        permissions: ScopedAccessPolicy,
    ) -> Result<()> {
        let permissions = permissions.normalized();
        sqlx::query(
            r#"
            INSERT INTO vehicle_user_grant (
                vehicle_id,
                user_id,
                granted_by_user_id,
                can_view,
                can_create,
                can_edit,
                can_delete
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (vehicle_id, user_id)
            DO UPDATE SET
                granted_by_user_id = EXCLUDED.granted_by_user_id,
                can_view = EXCLUDED.can_view,
                can_create = EXCLUDED.can_create,
                can_edit = EXCLUDED.can_edit,
                can_delete = EXCLUDED.can_delete,
                updated_at = now()
            "#,
        )
        .bind(vehicle_id)
        .bind(user_id)
        .bind(granted_by_user_id)
        .bind(permissions.can_view)
        .bind(permissions.can_create)
        .bind(permissions.can_edit)
        .bind(permissions.can_delete)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn list_vehicle_team_access(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Vec<DbScopedTeamAccess>> {
        let grants = sqlx::query_as::<_, DbScopedTeamAccess>(
            r#"
            SELECT
                g.id,
                g.name,
                g.slug,
                g.description,
                vtg.can_view,
                vtg.can_create,
                vtg.can_edit,
                vtg.can_delete,
                vtg.updated_at AS granted_at
            FROM vehicle_team_grant vtg
            JOIN capture_group g ON g.id = vtg.team_id
            WHERE vtg.vehicle_id = $1
            ORDER BY g.name ASC, g.slug ASC
            "#,
        )
        .bind(vehicle_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(grants)
    }

    pub async fn grant_vehicle_team_access(
        &self,
        vehicle_id: Uuid,
        team_id: Uuid,
        granted_by_user_id: Uuid,
        permissions: ScopedAccessPolicy,
    ) -> Result<()> {
        let permissions = permissions.normalized();
        sqlx::query(
            r#"
            INSERT INTO vehicle_team_grant (
                vehicle_id,
                team_id,
                granted_by_user_id,
                can_view,
                can_create,
                can_edit,
                can_delete
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (vehicle_id, team_id)
            DO UPDATE SET
                granted_by_user_id = EXCLUDED.granted_by_user_id,
                can_view = EXCLUDED.can_view,
                can_create = EXCLUDED.can_create,
                can_edit = EXCLUDED.can_edit,
                can_delete = EXCLUDED.can_delete,
                updated_at = now()
            "#,
        )
        .bind(vehicle_id)
        .bind(team_id)
        .bind(granted_by_user_id)
        .bind(permissions.can_view)
        .bind(permissions.can_create)
        .bind(permissions.can_edit)
        .bind(permissions.can_delete)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_vehicle(&self, vehicle_id: Uuid, user_id: Uuid) -> Result<Option<DbVehicle>> {
        let vehicle = sqlx::query_as::<_, DbVehicle>(
            r#"
            SELECT
                v.id,
                v.fleet_id,
                v.platform_id,
                v.platform_version_id,
                vpv.version_number AS platform_version_number,
                v.name,
                v.slug,
                v.description,
                v.created_at
            FROM vehicle v
            JOIN fleet f ON f.id = v.fleet_id
            LEFT JOIN vehicle_platform_version vpv ON vpv.id = v.platform_version_id
            WHERE v.id = $1
                AND (
                    v.owner_user_id = $2
                    OR f.owner_user_id = $2
                    OR EXISTS (
                        SELECT 1
                        FROM vehicle_user_grant vug
                        WHERE vug.vehicle_id = v.id AND vug.user_id = $2 AND vug.can_view
                    )
                    OR EXISTS (
                        SELECT 1
                        FROM vehicle_team_grant vtg
                        JOIN capture_group_member cgm ON cgm.group_id = vtg.team_id
                        WHERE vtg.vehicle_id = v.id AND cgm.user_id = $2 AND vtg.can_view
                    )
                    OR EXISTS (
                        SELECT 1
                        FROM fleet_user_grant fug
                        WHERE fug.fleet_id = v.fleet_id AND fug.user_id = $2 AND fug.can_view
                    )
                    OR EXISTS (
                        SELECT 1
                        FROM fleet_team_grant ftg
                        JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                        WHERE ftg.fleet_id = v.fleet_id AND cgm.user_id = $2 AND ftg.can_view
                    )
                )
            "#,
        )
        .bind(vehicle_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(vehicle)
    }

    pub async fn create_capture(
        &self,
        owner_user_id: Uuid,
        file_name: &str,
        content_type: Option<&str>,
        file_size: i64,
        s3_bucket: &str,
        s3_key: &str,
        checksum_sha256: &str,
        vehicle_id: Option<Uuid>,
        capture_kind: &str,
    ) -> Result<DbCapture> {
        let capture_id = sqlx::query_scalar::<_, Uuid>(
            r#"
            INSERT INTO capture_file (
                owner_user_id,
                file_name,
                content_type,
                file_size,
                s3_bucket,
                s3_key,
                checksum_sha256,
                vehicle_id,
                capture_kind
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id
            "#,
        )
        .bind(owner_user_id)
        .bind(file_name)
        .bind(content_type)
        .bind(file_size)
        .bind(s3_bucket)
        .bind(s3_key)
        .bind(checksum_sha256)
        .bind(vehicle_id)
        .bind(capture_kind)
        .fetch_one(&self.pool)
        .await?;

        self.get_accessible_capture(capture_id, owner_user_id)
            .await?
            .context("Created capture was not found")
    }

    pub async fn create_protocol_database(
        &self,
        owner_user_id: Uuid,
        name: &str,
        file_name: &str,
        content_type: Option<&str>,
        file_size: i64,
        s3_bucket: &str,
        s3_key: &str,
        checksum_sha256: &str,
        file_kind: &str,
        platform_id: Uuid,
        platform_version_id: Uuid,
    ) -> Result<DbProtocolDatabase> {
        let database_id = sqlx::query_scalar::<_, Uuid>(
            r#"
            INSERT INTO protocol_database (
                owner_user_id,
                name,
                file_name,
                content_type,
                file_size,
                s3_bucket,
                s3_key,
                checksum_sha256,
                file_kind,
                platform_id,
                platform_version_id
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            RETURNING id
            "#,
        )
        .bind(owner_user_id)
        .bind(name)
        .bind(file_name)
        .bind(content_type)
        .bind(file_size)
        .bind(s3_bucket)
        .bind(s3_key)
        .bind(checksum_sha256)
        .bind(file_kind)
        .bind(platform_id)
        .bind(platform_version_id)
        .fetch_one(&self.pool)
        .await?;

        self.get_protocol_database(database_id, owner_user_id)
            .await?
            .context("Created protocol database was not found")
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_protocol_database(
        &self,
        database_id: Uuid,
        owner_user_id: Uuid,
        name: &str,
        file_name: &str,
        content_type: Option<&str>,
        file_size: i64,
        checksum_sha256: &str,
        file_kind: &str,
    ) -> Result<Option<DbProtocolDatabase>> {
        let updated_id = sqlx::query_scalar::<_, Uuid>(
            r#"
            UPDATE protocol_database
            SET name = $3,
                file_name = $4,
                content_type = $5,
                file_size = $6,
                checksum_sha256 = $7,
                file_kind = $8,
                updated_at = now()
            WHERE id = $1 AND owner_user_id = $2
            RETURNING id
            "#,
        )
        .bind(database_id)
        .bind(owner_user_id)
        .bind(name)
        .bind(file_name)
        .bind(content_type)
        .bind(file_size)
        .bind(checksum_sha256)
        .bind(file_kind)
        .fetch_optional(&self.pool)
        .await?;

        match updated_id {
            Some(updated_id) => self.get_protocol_database(updated_id, owner_user_id).await,
            None => Ok(None),
        }
    }

    pub async fn delete_protocol_database(
        &self,
        database_id: Uuid,
        owner_user_id: Uuid,
    ) -> Result<Option<String>> {
        let row: Option<(String,)> = sqlx::query_as(
            r#"
            DELETE FROM protocol_database
            WHERE id = $1 AND owner_user_id = $2
            RETURNING s3_key
            "#,
        )
        .bind(database_id)
        .bind(owner_user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn list_protocol_databases_for_version(
        &self,
        platform_id: Uuid,
        platform_version_id: Uuid,
    ) -> Result<Vec<DbProtocolDatabase>> {
        let databases = sqlx::query_as::<_, DbProtocolDatabase>(
            r#"
            SELECT
                pd.id,
                owner.external_subject AS owner_subject,
                owner.display_name AS owner_display_name,
                pd.name,
                pd.file_name,
                pd.content_type,
                pd.file_size,
                pd.checksum_sha256,
                pd.s3_key,
                pd.file_kind,
                pd.platform_id,
                vp.name AS platform_name,
                pd.platform_version_id,
                vpv.version_number AS platform_version_number,
                vpv.label AS platform_version_label,
                pd.created_at AS uploaded_at
            FROM protocol_database pd
            JOIN app_user owner ON owner.id = pd.owner_user_id
            JOIN vehicle_platform vp ON vp.id = pd.platform_id
            JOIN vehicle_platform_version vpv ON vpv.id = pd.platform_version_id
            WHERE pd.platform_id = $1 AND pd.platform_version_id = $2
            ORDER BY pd.created_at ASC
            "#,
        )
        .bind(platform_id)
        .bind(platform_version_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(databases)
    }

    pub async fn list_protocol_databases(&self, user_id: Uuid) -> Result<Vec<DbProtocolDatabase>> {
        let databases = sqlx::query_as::<_, DbProtocolDatabase>(
            r#"
            SELECT
                pd.id,
                owner.external_subject AS owner_subject,
                owner.display_name AS owner_display_name,
                pd.name,
                pd.file_name,
                pd.content_type,
                pd.file_size,
                pd.checksum_sha256,
                pd.s3_key,
                pd.file_kind,
                pd.platform_id,
                vp.name AS platform_name,
                pd.platform_version_id,
                vpv.version_number AS platform_version_number,
                vpv.label AS platform_version_label,
                pd.created_at AS uploaded_at
            FROM protocol_database pd
            JOIN app_user owner ON owner.id = pd.owner_user_id
            JOIN vehicle_platform vp ON vp.id = pd.platform_id
            JOIN vehicle_platform_version vpv ON vpv.id = pd.platform_version_id
            WHERE pd.owner_user_id = $1
                OR vp.owner_user_id = $1
                OR EXISTS (
                    SELECT 1
                    FROM vehicle_platform_user_grant vtug
                    WHERE vtug.user_id = $1 AND vtug.vehicle_platform_id = vp.id AND vtug.can_view
                )
                OR EXISTS (
                    SELECT 1
                    FROM vehicle_platform_team_grant vttg
                    JOIN capture_group_member cgm ON cgm.group_id = vttg.team_id
                    WHERE cgm.user_id = $1
                        AND vttg.vehicle_platform_id = vp.id
                        AND vttg.can_view
                )
            ORDER BY pd.created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(databases)
    }

    pub async fn get_protocol_database(
        &self,
        database_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<DbProtocolDatabase>> {
        let database = sqlx::query_as::<_, DbProtocolDatabase>(
            r#"
            SELECT
                pd.id,
                owner.external_subject AS owner_subject,
                owner.display_name AS owner_display_name,
                pd.name,
                pd.file_name,
                pd.content_type,
                pd.file_size,
                pd.checksum_sha256,
                pd.s3_key,
                pd.file_kind,
                pd.platform_id,
                vp.name AS platform_name,
                pd.platform_version_id,
                vpv.version_number AS platform_version_number,
                vpv.label AS platform_version_label,
                pd.created_at AS uploaded_at
            FROM protocol_database pd
            JOIN app_user owner ON owner.id = pd.owner_user_id
            JOIN vehicle_platform vp ON vp.id = pd.platform_id
            JOIN vehicle_platform_version vpv ON vpv.id = pd.platform_version_id
            WHERE pd.id = $1
                AND (
                    pd.owner_user_id = $2
                    OR vp.owner_user_id = $2
                    OR EXISTS (
                        SELECT 1
                        FROM vehicle_platform_user_grant vtug
                        WHERE vtug.user_id = $2 AND vtug.vehicle_platform_id = vp.id AND vtug.can_view
                    )
                    OR EXISTS (
                        SELECT 1
                        FROM vehicle_platform_team_grant vttg
                        JOIN capture_group_member cgm ON cgm.group_id = vttg.team_id
                        WHERE cgm.user_id = $2
                            AND vttg.vehicle_platform_id = vp.id
                            AND vttg.can_view
                    )
                )
            "#,
        )
        .bind(database_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(database)
    }

    pub async fn list_accessible_captures(&self, user_id: Uuid) -> Result<Vec<DbCapture>> {
        let captures = sqlx::query_as::<_, DbCapture>(ACCESSIBLE_CAPTURES_QUERY)
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;

        Ok(captures)
    }

    pub async fn get_accessible_capture(
        &self,
        capture_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<DbCapture>> {
        let capture = sqlx::query_as::<_, DbCapture>(
            r#"
            SELECT *
            FROM (
                SELECT
                    cf.id,
                    owner.external_subject AS owner_subject,
                    owner.display_name AS owner_display_name,
                    cf.file_name,
                    cf.content_type,
                    cf.file_size,
                    cf.checksum_sha256,
                    cf.s3_key,
                    cf.created_at AS uploaded_at,
                    cf.total_message_count,
                    cf.decoded_sector_count,
                    cf.capture_kind,
                    f.id AS fleet_id,
                    f.name AS fleet_name,
                    v.id AS vehicle_id,
                    v.name AS vehicle_name,
                    vt.id AS platform_id,
                    vt.name AS platform_name,
                    CASE
                        WHEN cf.owner_user_id = $2 THEN 'owner'
                        ELSE COALESCE((
                            SELECT CASE MAX(permission_rank)
                                WHEN 4 THEN 'delete'
                                WHEN 3 THEN 'edit'
                                WHEN 2 THEN 'create'
                                ELSE 'view'
                            END
                            FROM (
                                SELECT CASE cgg.permission
                                    WHEN 'admin' THEN 3
                                    WHEN 'write' THEN 2
                                    ELSE 1
                                END AS permission_rank
                                FROM capture_group_grant cgg
                                JOIN capture_group_member cgm ON cgm.group_id = cgg.group_id
                                WHERE cgg.capture_id = cf.id AND cgm.user_id = $2

                                UNION ALL

                                SELECT CASE
                                    WHEN vug.can_delete THEN 4
                                    WHEN vug.can_edit THEN 3
                                    WHEN vug.can_create THEN 2
                                    WHEN vug.can_view THEN 1
                                    ELSE 0
                                END AS permission_rank
                                FROM vehicle_user_grant vug
                                WHERE vug.vehicle_id = v.id AND vug.user_id = $2 AND vug.can_view

                                UNION ALL

                                SELECT CASE
                                    WHEN vtg.can_delete THEN 4
                                    WHEN vtg.can_edit THEN 3
                                    WHEN vtg.can_create THEN 2
                                    WHEN vtg.can_view THEN 1
                                    ELSE 0
                                END AS permission_rank
                                FROM vehicle_team_grant vtg
                                JOIN capture_group_member cgm ON cgm.group_id = vtg.team_id
                                WHERE vtg.vehicle_id = v.id AND cgm.user_id = $2 AND vtg.can_view

                                UNION ALL

                                SELECT CASE
                                    WHEN fug.can_delete THEN 4
                                    WHEN fug.can_edit THEN 3
                                    WHEN fug.can_create THEN 2
                                    WHEN fug.can_view THEN 1
                                    ELSE 0
                                END AS permission_rank
                                FROM fleet_user_grant fug
                                WHERE fug.fleet_id = f.id AND fug.user_id = $2 AND fug.can_view

                                UNION ALL

                                SELECT CASE
                                    WHEN ftg.can_delete THEN 4
                                    WHEN ftg.can_edit THEN 3
                                    WHEN ftg.can_create THEN 2
                                    WHEN ftg.can_view THEN 1
                                    ELSE 0
                                END AS permission_rank
                                FROM fleet_team_grant ftg
                                JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                                WHERE ftg.fleet_id = f.id AND cgm.user_id = $2 AND ftg.can_view
                            ) permissions
                        ), 'none')
                    END AS effective_permission
                FROM capture_file cf
                JOIN app_user owner ON owner.id = cf.owner_user_id
                LEFT JOIN vehicle v ON v.id = cf.vehicle_id
                LEFT JOIN vehicle_platform vt ON vt.id = v.platform_id
                LEFT JOIN fleet f ON f.id = v.fleet_id
                WHERE cf.id = $1
            ) captures
            WHERE effective_permission <> 'none'
            "#,
        )
        .bind(capture_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(capture)
    }

    pub async fn user_owns_capture(&self, capture_id: Uuid, user_id: Uuid) -> Result<bool> {
        let count = sqlx::query_scalar::<_, i64>(
            r#"
            SELECT COUNT(*)
            FROM capture_file
            WHERE id = $1 AND owner_user_id = $2
            "#,
        )
        .bind(capture_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(count > 0)
    }

    pub async fn delete_capture(&self, capture_id: Uuid, user_id: Uuid) -> Result<bool> {
        let result = sqlx::query(
            r#"
            DELETE FROM capture_file
            WHERE id = $1 AND owner_user_id = $2
            "#,
        )
        .bind(capture_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_capture_vehicle(
        &self,
        capture_id: Uuid,
        vehicle_id: Option<Uuid>,
    ) -> Result<bool> {
        let result = sqlx::query(
            r#"
            UPDATE capture_file
            SET vehicle_id = $2,
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(capture_id)
        .bind(vehicle_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn replace_capture_decode_sectors(
        &self,
        capture_id: Uuid,
        total_message_count: i64,
        sectors: &[CaptureDecodeSectorWrite],
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            r#"
            DELETE FROM capture_decode_sector
            WHERE capture_id = $1
            "#,
        )
        .bind(capture_id)
        .execute(&mut *tx)
        .await?;

        for sector in sectors {
            sqlx::query(
                r#"
                INSERT INTO capture_decode_sector (
                    capture_id,
                    sector_index,
                    message_start_index,
                    message_count,
                    s3_key,
                    protocol_names,
                    protocol_counts_json,
                    search_text
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                "#,
            )
            .bind(capture_id)
            .bind(sector.sector_index)
            .bind(sector.message_start_index)
            .bind(sector.message_count)
            .bind(&sector.s3_key)
            .bind(&sector.protocol_names)
            .bind(&sector.protocol_counts_json)
            .bind(&sector.search_text)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query(
            r#"
            UPDATE capture_file
            SET total_message_count = $2,
                decoded_sector_count = $3,
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(capture_id)
        .bind(total_message_count)
        .bind(sectors.len() as i32)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    pub async fn list_capture_decode_sectors(
        &self,
        capture_id: Uuid,
    ) -> Result<Vec<DbCaptureDecodeSector>> {
        let sectors = sqlx::query_as::<_, DbCaptureDecodeSector>(
            r#"
            SELECT
                message_start_index,
                message_count,
                s3_key,
                protocol_counts_json
            FROM capture_decode_sector
            WHERE capture_id = $1
            ORDER BY sector_index ASC
            "#,
        )
        .bind(capture_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(sectors)
    }

    pub async fn list_capture_decode_sectors_filtered(
        &self,
        capture_id: Uuid,
        protocol: Option<&str>,
        query: Option<&str>,
    ) -> Result<Vec<DbCaptureDecodeSector>> {
        let sectors = sqlx::query_as::<_, DbCaptureDecodeSector>(
            r#"
            SELECT
                message_start_index,
                message_count,
                s3_key,
                protocol_counts_json
            FROM capture_decode_sector
            WHERE capture_id = $1
              AND ($2::TEXT IS NULL OR protocol_names @> ARRAY[$2::TEXT])
              AND ($3::TEXT IS NULL OR search_text ILIKE '%' || $3 || '%')
            ORDER BY sector_index ASC
            "#,
        )
        .bind(capture_id)
        .bind(protocol)
        .bind(query)
        .fetch_all(&self.pool)
        .await?;

        Ok(sectors)
    }

    pub async fn share_capture_with_group(
        &self,
        capture_id: Uuid,
        group_id: Uuid,
        granted_by_user_id: Uuid,
        permission: &str,
    ) -> Result<DbCaptureGroupGrant> {
        sqlx::query(
            r#"
            INSERT INTO capture_group_grant (capture_id, group_id, granted_by_user_id, permission)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (capture_id, group_id)
            DO UPDATE SET
                granted_by_user_id = EXCLUDED.granted_by_user_id,
                permission = EXCLUDED.permission,
                created_at = now()
            "#,
        )
        .bind(capture_id)
        .bind(group_id)
        .bind(granted_by_user_id)
        .bind(permission)
        .execute(&self.pool)
        .await?;

        let grant = sqlx::query_as::<_, DbCaptureGroupGrant>(
            r#"
            SELECT
                cgg.capture_id,
                cgg.group_id,
                g.name AS group_name,
                cgg.permission,
                cgg.created_at AS granted_at
            FROM capture_group_grant cgg
            JOIN capture_group g ON g.id = cgg.group_id
            WHERE cgg.capture_id = $1 AND cgg.group_id = $2
            "#,
        )
        .bind(capture_id)
        .bind(group_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(grant)
    }

    async fn group_membership(
        &self,
        group_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<DbGroupMembership>> {
        let membership = sqlx::query_as::<_, DbGroupMembership>(
            r#"
            SELECT
                g.id,
                g.name,
                g.slug,
                g.description,
                gm.role AS membership_role,
                g.created_at
            FROM capture_group g
            JOIN capture_group_member gm ON gm.group_id = g.id
            WHERE g.id = $1 AND gm.user_id = $2
            "#,
        )
        .bind(group_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(membership)
    }

    // ────────────────────────────────────────────────────────────────────
    // Devices
    // ────────────────────────────────────────────────────────────────────

    pub async fn create_device(
        &self,
        owner_user_id: Uuid,
        agent_id: &str,
        name: &str,
        description: Option<&str>,
        vehicle_id: Option<Uuid>,
    ) -> Result<DbDevice> {
        let inserted_id = sqlx::query_scalar::<_, Uuid>(
            r#"
            INSERT INTO device (
                owner_user_id, agent_id, name, description, vehicle_id
            )
            VALUES ($1, $2, $3, $4, $5)
            RETURNING id
            "#,
        )
        .bind(owner_user_id)
        .bind(agent_id)
        .bind(name)
        .bind(description)
        .bind(vehicle_id)
        .fetch_one(&self.pool)
        .await?;

        self.get_device(inserted_id, owner_user_id)
            .await?
            .context("Created device row was not found")
    }

    pub async fn list_devices_for_user(&self, user_id: Uuid) -> Result<Vec<DbDevice>> {
        let devices = sqlx::query_as::<_, DbDevice>(
            r#"
            SELECT
                d.id,
                d.owner_user_id,
                d.agent_id,
                d.name,
                d.description,
                d.vehicle_id,
                v.name AS vehicle_name,
                v.fleet_id AS fleet_id,
                f.name AS fleet_name,
                d.created_at,
                d.updated_at
            FROM device d
            LEFT JOIN vehicle v ON v.id = d.vehicle_id
            LEFT JOIN fleet f ON f.id = v.fleet_id
            WHERE d.owner_user_id = $1
            ORDER BY d.created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(devices)
    }

    pub async fn get_device(&self, device_id: Uuid, user_id: Uuid) -> Result<Option<DbDevice>> {
        let device = sqlx::query_as::<_, DbDevice>(
            r#"
            SELECT
                d.id,
                d.owner_user_id,
                d.agent_id,
                d.name,
                d.description,
                d.vehicle_id,
                v.name AS vehicle_name,
                v.fleet_id AS fleet_id,
                f.name AS fleet_name,
                d.created_at,
                d.updated_at
            FROM device d
            LEFT JOIN vehicle v ON v.id = d.vehicle_id
            LEFT JOIN fleet f ON f.id = v.fleet_id
            WHERE d.id = $1 AND d.owner_user_id = $2
            "#,
        )
        .bind(device_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(device)
    }

    /// Update a device's metadata. Pass `Some(None)` to clear `vehicle_id`,
    /// `None` to leave it unchanged. Same convention for `name` and
    /// `description`.
    pub async fn update_device(
        &self,
        device_id: Uuid,
        owner_user_id: Uuid,
        name: Option<&str>,
        description: Option<Option<&str>>,
        vehicle_id: Option<Option<Uuid>>,
    ) -> Result<Option<DbDevice>> {
        let updated_id = sqlx::query_scalar::<_, Uuid>(
            r#"
            UPDATE device
            SET
                name        = COALESCE($3, name),
                description = CASE
                                WHEN $4::boolean THEN $5
                                ELSE description
                              END,
                vehicle_id  = CASE
                                WHEN $6::boolean THEN $7
                                ELSE vehicle_id
                              END,
                updated_at  = now()
            WHERE id = $1 AND owner_user_id = $2
            RETURNING id
            "#,
        )
        .bind(device_id)
        .bind(owner_user_id)
        .bind(name)
        .bind(description.is_some())
        .bind(description.flatten())
        .bind(vehicle_id.is_some())
        .bind(vehicle_id.flatten())
        .fetch_optional(&self.pool)
        .await?;

        match updated_id {
            Some(id) => self.get_device(id, owner_user_id).await,
            None => Ok(None),
        }
    }

    pub async fn delete_device(&self, device_id: Uuid, owner_user_id: Uuid) -> Result<bool> {
        let rows = sqlx::query(
            r#"
            DELETE FROM device
            WHERE id = $1 AND owner_user_id = $2
            "#,
        )
        .bind(device_id)
        .bind(owner_user_id)
        .execute(&self.pool)
        .await?;
        Ok(rows.rows_affected() > 0)
    }

    pub async fn device_agent_id_taken(&self, agent_id: &str) -> Result<bool> {
        let exists: (bool,) =
            sqlx::query_as("SELECT EXISTS(SELECT 1 FROM device WHERE agent_id = $1)")
                .bind(agent_id)
                .fetch_one(&self.pool)
                .await?;
        Ok(exists.0)
    }
}

const ACCESSIBLE_CAPTURES_QUERY: &str = r#"
    SELECT *
    FROM (
        SELECT
            cf.id,
            owner.external_subject AS owner_subject,
            owner.display_name AS owner_display_name,
            cf.file_name,
            cf.content_type,
            cf.file_size,
            cf.checksum_sha256,
            cf.s3_key,
            cf.created_at AS uploaded_at,
            cf.total_message_count,
            cf.decoded_sector_count,
            cf.capture_kind,
            f.id AS fleet_id,
            f.name AS fleet_name,
            v.id AS vehicle_id,
            v.name AS vehicle_name,
            vt.id AS platform_id,
            vt.name AS platform_name,
            CASE
                WHEN cf.owner_user_id = $1 THEN 'owner'
                ELSE COALESCE((
                    SELECT CASE MAX(permission_rank)
                        WHEN 4 THEN 'delete'
                        WHEN 3 THEN 'edit'
                        WHEN 2 THEN 'create'
                        ELSE 'view'
                    END
                    FROM (
                        SELECT CASE cgg.permission
                            WHEN 'admin' THEN 3
                            WHEN 'write' THEN 2
                            ELSE 1
                        END AS permission_rank
                        FROM capture_group_grant cgg
                        JOIN capture_group_member cgm ON cgm.group_id = cgg.group_id
                        WHERE cgg.capture_id = cf.id AND cgm.user_id = $1

                        UNION ALL

                        SELECT CASE
                            WHEN vug.can_delete THEN 4
                            WHEN vug.can_edit THEN 3
                            WHEN vug.can_create THEN 2
                            WHEN vug.can_view THEN 1
                            ELSE 0
                        END AS permission_rank
                        FROM vehicle_user_grant vug
                        WHERE vug.vehicle_id = v.id AND vug.user_id = $1 AND vug.can_view

                        UNION ALL

                        SELECT CASE
                            WHEN fug.can_delete THEN 4
                            WHEN fug.can_edit THEN 3
                            WHEN fug.can_create THEN 2
                            WHEN fug.can_view THEN 1
                            ELSE 0
                        END AS permission_rank
                        FROM fleet_user_grant fug
                        WHERE fug.fleet_id = f.id AND fug.user_id = $1 AND fug.can_view
                    ) permissions
                ), 'none')
            END AS effective_permission
        FROM capture_file cf
        JOIN app_user owner ON owner.id = cf.owner_user_id
        LEFT JOIN vehicle v ON v.id = cf.vehicle_id
        LEFT JOIN vehicle_platform vt ON vt.id = v.platform_id
        LEFT JOIN fleet f ON f.id = v.fleet_id
        WHERE cf.owner_user_id = $1
           OR EXISTS (
               SELECT 1
               FROM capture_group_grant cgg
               JOIN capture_group_member cgm ON cgm.group_id = cgg.group_id
               WHERE cgg.capture_id = cf.id AND cgm.user_id = $1
           )
           OR EXISTS (
               SELECT 1
               FROM vehicle_user_grant vug
               WHERE vug.vehicle_id = v.id AND vug.user_id = $1 AND vug.can_view
           )
                   OR EXISTS (
                       SELECT 1
                       FROM vehicle_team_grant vtg
                       JOIN capture_group_member cgm ON cgm.group_id = vtg.team_id
                       WHERE vtg.vehicle_id = v.id AND cgm.user_id = $1 AND vtg.can_view
                   )
           OR EXISTS (
               SELECT 1
               FROM fleet_user_grant fug
               WHERE fug.fleet_id = f.id AND fug.user_id = $1 AND fug.can_view
           )
                   OR EXISTS (
                       SELECT 1
                       FROM fleet_team_grant ftg
                       JOIN capture_group_member cgm ON cgm.group_id = ftg.team_id
                       WHERE ftg.fleet_id = f.id AND cgm.user_id = $1 AND ftg.can_view
                   )
    ) captures
    WHERE effective_permission <> 'none'
    ORDER BY uploaded_at DESC
"#;
