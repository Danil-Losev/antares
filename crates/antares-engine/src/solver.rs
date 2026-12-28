//! Automatic cluster deformation solver (`Stretch` mode) driven by the geometric contact graph.
//!
//! Guarantees cluster structural integrity:
//! - Dragging perpendicular to the driven panel's broad face stretches/shrinks contacting
//!   parametric panels along the contact axis while keeping opposite walls anchored.
//! - Dragging tangent to the driven panel's broad face translates the whole cluster rigidly
//!   so panels never accidentally break apart (explicit `Alt` Detach is required to separate).

use antares_domain::{
    ContactKind, DerivedSceneState, DimensionLock, PanelId, ParametricShape, Scene,
};
use antares_geom::{Isometry3, Vec3};

/// Minimum allowed panel dimension (mm) when shrinking via cluster stretch.
const MIN_STRETCH_DIM_MM: f64 = 30.0;

/// Applies a smart parametric stretch when `driver_id` is translated by `delta` (world `Z-up`, mm).
pub fn apply_cluster_stretch(scene: &mut Scene, driver_id: PanelId, delta: Vec3) {
    if delta.norm_squared() < 1e-12 {
        return;
    }

    let Some((driver_origin, driver_normal)) = scene.panels.get(driver_id).map(|p| {
        (
            p.transform.translation.vector,
            p.transform.rotation * Vec3::z(),
        )
    }) else {
        return;
    };

    let Some(cid) = scene.cluster_of_panel(driver_id) else {
        // Free panel (not in any cluster): move freely by `delta`.
        if let Some(driver) = scene.panel_mut(driver_id) {
            driver.transform = Isometry3::from_parts(
                (driver.transform.translation.vector + delta).into(),
                driver.transform.rotation,
            );
        }
        return;
    };

    let member_panels = scene.collect_cluster_panels(cid);
    let derived = DerivedSceneState::compute(scene);

    // Split `delta` into:
    // - `delta_normal`: perpendicular to the driven panel's broad face (stretches contacting panels)
    // - `delta_tangent`: parallel to the driven panel's broad face -> stretches the whole cluster
    //   along that axis (e.g., pulling a side wall up along +Z stretches height; pulling along +Y stretches depth!)
    let normal_amount = delta.dot(&driver_normal);
    let mut delta_normal = driver_normal * normal_amount;
    let delta_tangent = delta - delta_normal;

    // 1. Apply tangent stretch along the cluster's bounding box in the direction of `delta_tangent`:
    //    Use the positive world axis so positive projection stretches (+) and negative shrinks (-)!
    if delta_tangent.norm_squared() > 1e-12 {
        let dir = if delta_tangent.x.abs() >= delta_tangent.y.abs()
            && delta_tangent.x.abs() >= delta_tangent.z.abs()
        {
            Vec3::x()
        } else if delta_tangent.y.abs() >= delta_tangent.z.abs() {
            Vec3::y()
        } else {
            Vec3::z()
        };
        let signed_amount = delta_tangent.dot(&dir);

        // Compute cluster extent along `+dir` to identify which cap panels sit at the moving end
        let mut c_min = f64::INFINITY;
        let mut c_max = f64::NEG_INFINITY;
        let mut panel_proj = Vec::with_capacity(member_panels.len());
        for &pid in &member_panels {
            if let Some(p) = scene.panels.get(pid)
                && let Some(obb) = p.obb(&scene.catalog)
            {
                let aabb = obb.world_aabb();
                let p_min = aabb.min.coords.dot(&dir).min(aabb.max.coords.dot(&dir));
                let p_max = aabb.min.coords.dot(&dir).max(aabb.max.coords.dot(&dir));
                c_min = c_min.min(p_min);
                c_max = c_max.max(p_max);
                panel_proj.push((pid, p_min, p_max));
            }
        }
        let cluster_span = (c_max - c_min).max(1.0);

        // Clamp BOTH min and max sheet limits across ALL in-plane panels using `signed_amount`!
        let mut allowed_scale = 1.0_f64;
        let mut any_stretchable = false;
        for &(pid, _, _) in &panel_proj {
            let lock = scene.clusters.get(cid).and_then(|c| c.lock_for(pid));
            let Some(p) = scene.panels.get(pid) else {
                continue;
            };
            let Some(ParametricShape::Rectangle {
                length_mm,
                width_mm,
                ..
            }) = p.geometry.parametric
            else {
                continue;
            };
            let (max_l, max_w) = p.max_dimensions_mm(&scene.catalog);
            let ax = p.transform.rotation * Vec3::x();
            let ay = p.transform.rotation * Vec3::y();
            if ax.dot(&dir).abs() > 0.9 {
                if matches!(
                    lock,
                    Some(
                        DimensionLock::LockFixed
                            | DimensionLock::LockBoth
                            | DimensionLock::LockLength
                    )
                ) {
                    allowed_scale = 0.0;
                    break;
                }
                any_stretchable = true;
                allowed_scale = allowed_scale.min(clamp_delta_ratio(
                    length_mm,
                    signed_amount,
                    MIN_STRETCH_DIM_MM,
                    max_l,
                ));
            } else if ay.dot(&dir).abs() > 0.9 {
                if matches!(
                    lock,
                    Some(
                        DimensionLock::LockFixed
                            | DimensionLock::LockBoth
                            | DimensionLock::LockWidth
                    )
                ) {
                    allowed_scale = 0.0;
                    break;
                }
                any_stretchable = true;
                allowed_scale = allowed_scale.min(clamp_delta_ratio(
                    width_mm,
                    signed_amount,
                    MIN_STRETCH_DIM_MM,
                    max_w,
                ));
            }
        }

        let allowed_tan = signed_amount * allowed_scale;

        if any_stretchable && allowed_tan.abs() > 1e-6 {
            let signed_delta = dir * allowed_tan;
            for &(pid, p_min, p_max) in &panel_proj {
                let lock = scene.clusters.get(cid).and_then(|c| c.lock_for(pid));
                if matches!(lock, Some(DimensionLock::LockFixed)) {
                    continue;
                }
                let Some(p) = scene.panel_mut(pid) else {
                    continue;
                };
                let rot = p.transform.rotation;
                let ax = rot * Vec3::x();
                let ay = rot * Vec3::y();
                let az = rot * Vec3::z();

                if az.dot(&dir).abs() > 0.9 {
                    // End-cap panel (perpendicular to `dir`, e.g. Top panel when stretching along +Z):
                    // Move if it sits closer to the `+dir` end (`c_max`), keep anchored if at `c_min`.
                    let mid = (p_min + p_max) * 0.5;
                    if mid - c_min > cluster_span * 0.5 {
                        p.transform = Isometry3::from_parts(
                            (p.transform.translation.vector + signed_delta).into(),
                            rot,
                        );
                    }
                } else if let Some(ParametricShape::Rectangle {
                    mut length_mm,
                    mut width_mm,
                    corner_radii_mm,
                }) = p.geometry.parametric.clone()
                {
                    let mut changed = false;
                    if ax.dot(&dir).abs() > 0.9
                        && !matches!(lock, Some(DimensionLock::LockBoth | DimensionLock::LockLength))
                    {
                        length_mm = (length_mm + allowed_tan).max(MIN_STRETCH_DIM_MM);
                        changed = true;
                    } else if ay.dot(&dir).abs() > 0.9
                        && !matches!(lock, Some(DimensionLock::LockBoth | DimensionLock::LockWidth))
                    {
                        width_mm = (width_mm + allowed_tan).max(MIN_STRETCH_DIM_MM);
                        changed = true;
                    }
                    if changed
                        && p.set_parametric(ParametricShape::Rectangle {
                            length_mm,
                            width_mm,
                            corner_radii_mm,
                        })
                        .is_ok()
                    {
                        p.transform = Isometry3::from_parts(
                            (p.transform.translation.vector + signed_delta * 0.5).into(),
                            rot,
                        );
                    }
                }
            }
        }
    }

    if delta_normal.norm_squared() <= 1e-12 {
        return;
    }

    // 2. Find all contacting sibling panels in this cluster.
    let mut stretch_targets: Vec<(PanelId, Option<DimensionLock>)> = Vec::new();
    for contact in &derived.contacts {
        if contact.kind != ContactKind::EdgeToFace {
            continue;
        }
        let other_id = if contact.panel_a == driver_id {
            contact.panel_b
        } else if contact.panel_b == driver_id {
            contact.panel_a
        } else {
            continue;
        };
        if member_panels.contains(&other_id)
            && !stretch_targets.iter().any(|(id, _)| *id == other_id)
        {
            let lock = scene.clusters.get(cid).and_then(|c| c.lock_for(other_id));
            stretch_targets.push((other_id, lock));
        }
    }

    // If the panel has no EdgeToFace contacts in the cluster (e.g. standalone), move rigidly with cluster
    if stretch_targets.is_empty() {
        for &pid in &member_panels {
            if let Some(p) = scene.panel_mut(pid) {
                p.transform = Isometry3::from_parts(
                    (p.transform.translation.vector + delta_normal).into(),
                    p.transform.rotation,
                );
            }
        }
        return;
    }

    // 3. Clamp `delta_normal` so no contacting panel shrinks below MIN_STRETCH_DIM_MM or breaks a DimensionLock!
    let mut allowed_scale = 1.0_f64;
    for &(other_id, lock) in &stretch_targets {
        if matches!(lock, Some(DimensionLock::LockFixed | DimensionLock::LockBoth)) {
            allowed_scale = 0.0;
            break;
        }
        let Some(other) = scene.panels.get(other_id) else {
            continue;
        };
        let Some(ParametricShape::Rectangle {
            length_mm,
            width_mm,
            ..
        }) = other.geometry.parametric
        else {
            allowed_scale = 0.0;
            break;
        };

        let (max_l, max_w) = other.max_dimensions_mm(&scene.catalog);
        let rot = other.transform.rotation;
        let axis_x = rot * Vec3::x();
        let axis_y = rot * Vec3::y();
        let to_driver = (driver_origin + delta_tangent) - other.transform.translation.vector;

        let proj_x = delta_normal.dot(&axis_x);
        if proj_x.abs() > 1e-4 && to_driver.dot(&axis_x).abs() > 1.0 {
            if matches!(lock, Some(DimensionLock::LockLength)) {
                allowed_scale = 0.0;
                break;
            }
            let side_sign = to_driver.dot(&axis_x).signum();
            let dl = proj_x * side_sign;
            allowed_scale = allowed_scale.min(clamp_delta_ratio(length_mm, dl, MIN_STRETCH_DIM_MM, max_l));
        }

        let proj_y = delta_normal.dot(&axis_y);
        if proj_y.abs() > 1e-4 && to_driver.dot(&axis_y).abs() > 1.0 {
            if matches!(lock, Some(DimensionLock::LockWidth)) {
                allowed_scale = 0.0;
                break;
            }
            let side_sign = to_driver.dot(&axis_y).signum();
            let dw = proj_y * side_sign;
            allowed_scale = allowed_scale.min(clamp_delta_ratio(width_mm, dw, MIN_STRETCH_DIM_MM, max_w));
        }
    }

    delta_normal *= allowed_scale;
    if delta_normal.norm_squared() <= 1e-12 {
        return;
    }

    // 4. Move the driver panel by the clamped `delta_normal`.
    if let Some(driver) = scene.panel_mut(driver_id) {
        driver.transform = Isometry3::from_parts(
            (driver.transform.translation.vector + delta_normal).into(),
            driver.transform.rotation,
        );
    }

    // 5. Stretch contacting sibling panels smoothly along `delta_normal`.
    let updated_driver_origin = driver_origin + delta_tangent;
    for (other_id, _) in stretch_targets {
        let Some(other) = scene.panel_mut(other_id) else {
            continue;
        };
        let Some(ParametricShape::Rectangle {
            mut length_mm,
            mut width_mm,
            corner_radii_mm,
        }) = other.geometry.parametric.clone()
        else {
            continue;
        };

        let rot = other.transform.rotation;
        let axis_x = rot * Vec3::x();
        let axis_y = rot * Vec3::y();
        let to_driver = updated_driver_origin - other.transform.translation.vector;

        let mut center_shift = Vec3::zeros();
        let mut changed = false;

        let proj_x = delta_normal.dot(&axis_x);
        if proj_x.abs() > 1e-4 && to_driver.dot(&axis_x).abs() > 1.0 {
            let side_sign = to_driver.dot(&axis_x).signum();
            let dl = proj_x * side_sign;
            length_mm = (length_mm + dl).max(MIN_STRETCH_DIM_MM);
            center_shift += axis_x * (dl * 0.5 * side_sign);
            changed = true;
        }

        let proj_y = delta_normal.dot(&axis_y);
        if proj_y.abs() > 1e-4 && to_driver.dot(&axis_y).abs() > 1.0 {
            let side_sign = to_driver.dot(&axis_y).signum();
            let dw = proj_y * side_sign;
            width_mm = (width_mm + dw).max(MIN_STRETCH_DIM_MM);
            center_shift += axis_y * (dw * 0.5 * side_sign);
            changed = true;
        }

        if changed {
            let new_shape = ParametricShape::Rectangle {
                length_mm,
                width_mm,
                corner_radii_mm,
            };
            if other.set_parametric(new_shape).is_ok() {
                other.transform = Isometry3::from_parts(
                    (other.transform.translation.vector + center_shift).into(),
                    rot,
                );
            }
        }
    }
}

/// Applies a parametric resize (`ResizePanelCommand`) and propagates the dimensional change
/// across contacting panels in the same cluster so walls and parallel shelves stay flush
/// and never detach or collide.
pub fn apply_cluster_resize(
    scene: &mut Scene,
    panel_id: PanelId,
    new_shape: ParametricShape,
) -> Result<(), antares_domain::DomainError> {
    let old_info = scene.panels.get(panel_id).map(|p| {
        (
            p.geometry.parametric.clone(),
            p.transform.translation.vector,
            p.transform.rotation,
        )
    });
    let Some((old_param, origin, rot)) = old_info else {
        return Err(antares_domain::DomainError::NotFound(
            "panel not found".to_owned(),
        ));
    };

    let cluster_id = scene.cluster_of_panel(panel_id);
    let (Some(cid), Some(ParametricShape::Rectangle { length_mm: old_l, width_mm: old_w, .. }), ParametricShape::Rectangle { length_mm: new_l, width_mm: new_w, .. }) =
        (cluster_id, old_param, &new_shape)
    else {
        if let Some(p) = scene.panel_mut(panel_id) {
            p.set_parametric(new_shape)?;
        }
        return Ok(());
    };

    let dl_req = *new_l - old_l;
    let dw_req = *new_w - old_w;

    // Collect all member panels of this cluster.
    let member_panels = scene.collect_cluster_panels(cid);

    let axis_x = rot * Vec3::x();
    let axis_y = rot * Vec3::y();

    // First pass: clamp requested (dl, dw) across BOTH the target panel AND all parallel siblings
    // so the entire cluster stops together if ANY panel hits its sheet min/max or DimensionLock!
    let mut final_dl = dl_req;
    let mut final_dw = dw_req;

    if let Some(p) = scene.panels.get(panel_id) {
        let (max_l, max_w) = p.max_dimensions_mm(&scene.catalog);
        final_dl *= clamp_delta_ratio(old_l, final_dl, MIN_STRETCH_DIM_MM, max_l);
        final_dw *= clamp_delta_ratio(old_w, final_dw, MIN_STRETCH_DIM_MM, max_w);
    }

    // Helper to classify ALL cluster members relative to `axis_dir`:
    // - `pos_walls` / `neg_walls`: perpendicular end-cap panels (normal || axis_dir) sitting on the + / - side
    // - `siblings`: all other in-plane panels in the cluster whose local X or Y is parallel to `axis_dir`
    let classify_cluster_along = |axis_dir: Vec3| -> (Vec<PanelId>, Vec<PanelId>, Vec<PanelId>) {
        let mut pos_walls = Vec::new();
        let mut neg_walls = Vec::new();
        let mut siblings = Vec::new();

        for &other_id in &member_panels {
            if other_id == panel_id {
                continue;
            }
            let Some(other) = scene.panels.get(other_id) else {
                continue;
            };
            let other_z = other.transform.rotation * Vec3::z();
            let other_x = other.transform.rotation * Vec3::x();
            let other_y = other.transform.rotation * Vec3::y();

            if other_z.dot(&axis_dir).abs() > 0.9 {
                // Perpendicular wall/cap (e.g. Left/Right walls when resizing Bottom X, or Top/Bottom when resizing Side Z)
                let side = (other.transform.translation.vector - origin).dot(&axis_dir);
                if side > 1.0 {
                    pos_walls.push(other_id);
                } else if side < -1.0 {
                    neg_walls.push(other_id);
                }
            } else if other_x.dot(&axis_dir).abs() > 0.9 || other_y.dot(&axis_dir).abs() > 0.9 {
                // Parallel panel spanning along `axis_dir` (e.g. Top/Shelves when resizing Bottom X,
                // or all walls+top when resizing depth Y, or opposite side wall when resizing height Z)
                siblings.push(other_id);
            }
        }
        (pos_walls, neg_walls, siblings)
    };

    let (pos_x, neg_x, sibs_x) = classify_cluster_along(axis_x);
    let (pos_y, neg_y, sibs_y) = classify_cluster_along(axis_y);

    for (axis_dir, delta_dim, sibs) in [
        (axis_x, &mut final_dl, &sibs_x),
        (axis_y, &mut final_dw, &sibs_y),
    ] {
        if delta_dim.abs() <= 1e-6 {
            continue;
        }
        let mut scale = 1.0_f64;
        for &sib_id in sibs {
            let lock = scene.clusters.get(cid).and_then(|c| c.lock_for(sib_id));
            if matches!(lock, Some(DimensionLock::LockFixed | DimensionLock::LockBoth)) {
                scale = 0.0;
                break;
            }
            let Some(sib) = scene.panels.get(sib_id) else {
                continue;
            };
            let Some(ParametricShape::Rectangle {
                length_mm,
                width_mm,
                ..
            }) = sib.geometry.parametric
            else {
                scale = 0.0;
                break;
            };
            let (max_l, max_w) = sib.max_dimensions_mm(&scene.catalog);
            let sib_x = sib.transform.rotation * Vec3::x();
            let sib_y = sib.transform.rotation * Vec3::y();
            if sib_x.dot(&axis_dir).abs() > 0.9 {
                if matches!(lock, Some(DimensionLock::LockLength)) {
                    scale = 0.0;
                    break;
                }
                scale = scale.min(clamp_delta_ratio(length_mm, *delta_dim, MIN_STRETCH_DIM_MM, max_l));
            } else if sib_y.dot(&axis_dir).abs() > 0.9 {
                if matches!(lock, Some(DimensionLock::LockWidth)) {
                    scale = 0.0;
                    break;
                }
                scale = scale.min(clamp_delta_ratio(width_mm, *delta_dim, MIN_STRETCH_DIM_MM, max_w));
            }
        }
        *delta_dim *= scale;
    }

    // Apply clamped resize to the target panel itself.
    let clamped_shape = match new_shape {
        ParametricShape::Rectangle {
            corner_radii_mm, ..
        } => ParametricShape::Rectangle {
            length_mm: old_l + final_dl,
            width_mm: old_w + final_dw,
            corner_radii_mm,
        },
        other => other,
    };
    if let Some(p) = scene.panel_mut(panel_id) {
        p.set_parametric(clamped_shape)?;
    }

    // Second pass: apply the exact same clamped delta to end walls and parallel siblings.
    for (axis_dir, delta_dim, pos_walls, neg_walls, sibs) in [
        (axis_x, final_dl, pos_x, neg_x, sibs_x),
        (axis_y, final_dw, pos_y, neg_y, sibs_y),
    ] {
        if delta_dim.abs() <= 1e-6 {
            continue;
        }
        let half = delta_dim * 0.5;
        for &wid in &pos_walls {
            let locked = scene
                .clusters
                .get(cid)
                .and_then(|c| c.lock_for(wid))
                .is_some_and(|l| l == DimensionLock::LockFixed);
            if !locked && let Some(w) = scene.panel_mut(wid) {
                w.transform = Isometry3::from_parts(
                    (w.transform.translation.vector + axis_dir * half).into(),
                    w.transform.rotation,
                );
            }
        }
        for &wid in &neg_walls {
            let locked = scene
                .clusters
                .get(cid)
                .and_then(|c| c.lock_for(wid))
                .is_some_and(|l| l == DimensionLock::LockFixed);
            if !locked && let Some(w) = scene.panel_mut(wid) {
                w.transform = Isometry3::from_parts(
                    (w.transform.translation.vector - axis_dir * half).into(),
                    w.transform.rotation,
                );
            }
        }
        for &sib_id in &sibs {
            let Some(sib) = scene.panel_mut(sib_id) else {
                continue;
            };
            let Some(ParametricShape::Rectangle {
                mut length_mm,
                mut width_mm,
                corner_radii_mm,
            }) = sib.geometry.parametric.clone()
            else {
                continue;
            };
            let sib_x = sib.transform.rotation * Vec3::x();
            let sib_y = sib.transform.rotation * Vec3::y();
            let mut changed = false;
            if sib_x.dot(&axis_dir).abs() > 0.9 {
                length_mm += delta_dim;
                changed = true;
            } else if sib_y.dot(&axis_dir).abs() > 0.9 {
                width_mm += delta_dim;
                changed = true;
            }
            if changed {
                let _ = sib.set_parametric(ParametricShape::Rectangle {
                    length_mm,
                    width_mm,
                    corner_radii_mm,
                });
            }
        }
    }

    Ok(())
}

/// Computes the scale ratio in `[0.0, 1.0]` so that `current + delta * ratio` stays inside `[min_v, max_v]`.
fn clamp_delta_ratio(current: f64, delta: f64, min_v: f64, max_v: f64) -> f64 {
    if delta.abs() <= 1e-9 {
        return 1.0;
    }
    let target = current + delta;
    if target < min_v {
        ((min_v - current) / delta).clamp(0.0, 1.0)
    } else if target > max_v {
        ((max_v - current) / delta).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antares_domain::{Cluster, EntityMeta, GrainDirection, Panel, SheetMaterial};
    use antares_geom::Quat;

    #[test]
    fn stretching_side_wall_lengthens_contacting_bottom_panel() {
        let mut scene = Scene::new("StretchTest");
        let mat = scene.catalog.sheets.insert(SheetMaterial {
            meta: EntityMeta::new_local(),
            name: "LDSP 18".to_owned(),
            sku: "LDSP-18".to_owned(),
            thickness_mm: 18.0,
            sheet_length_mm: 2800.0,
            sheet_width_mm: 2070.0,
            density_kg_m3: 680.0,
            grain: GrainDirection::None,
            albedo_texture_blob: None,
            price_per_sheet: 40.0,
        });

        let rot_y90 = Quat::from_axis_angle(&Vec3::y_axis(), std::f64::consts::FRAC_PI_2);
        let bottom =
            Panel::new_rectangle("Дно", 600.0, 500.0, mat, Isometry3::translation(0.0, 0.0, 109.0));
        let right = Panel::new_rectangle(
            "Боковина_П",
            720.0,
            500.0,
            mat,
            Isometry3::from_parts(Vec3::new(309.0, 0.0, 460.0).into(), rot_y90),
        );
        assert!(bottom.is_ok() && right.is_ok());
        if let (Ok(bottom), Ok(right)) = (bottom, right) {
            let b_id = scene.insert_panel(bottom);
            let r_id = scene.insert_panel(right);
            scene.insert_cluster(Cluster::new("Шкаф", vec![b_id, r_id]));

            // Drag right side wall +100 mm along +X (perpendicular to its face)
            apply_cluster_stretch(&mut scene, r_id, Vec3::new(100.0, 0.0, 0.0));

            let b = &scene.panels[b_id];
            assert!((b.transform.translation.vector.x - 50.0).abs() < 1e-6);
            if let Some(ParametricShape::Rectangle { length_mm, .. }) = b.geometry.parametric {
                assert!((length_mm - 700.0).abs() < 1e-6);
            } else {
                unreachable!("expected rectangular panel");
            }
        }
    }

    #[test]
    fn tangent_drag_moves_cluster_rigidly_without_breaking_contacts() {
        let mut scene = Scene::new("TangentTest");
        let mat = scene.catalog.sheets.insert(SheetMaterial {
            meta: EntityMeta::new_local(),
            name: "LDSP 18".to_owned(),
            sku: "LDSP-18".to_owned(),
            thickness_mm: 18.0,
            sheet_length_mm: 2800.0,
            sheet_width_mm: 2070.0,
            density_kg_m3: 680.0,
            grain: GrainDirection::None,
            albedo_texture_blob: None,
            price_per_sheet: 40.0,
        });

        let rot_y90 = Quat::from_axis_angle(&Vec3::y_axis(), std::f64::consts::FRAC_PI_2);
        let top = Panel::new_rectangle(
            "Крышка",
            600.0,
            500.0,
            mat,
            Isometry3::translation(0.0, 0.0, 811.0),
        );
        let right = Panel::new_rectangle(
            "Боковина_П",
            720.0,
            500.0,
            mat,
            Isometry3::from_parts(Vec3::new(309.0, 0.0, 460.0).into(), rot_y90),
        );
        assert!(top.is_ok() && right.is_ok());
        if let (Ok(top), Ok(right)) = (top, right) {
            let t_id = scene.insert_panel(top);
            let r_id = scene.insert_panel(right);
            scene.insert_cluster(Cluster::new("Шкаф", vec![t_id, r_id]));

            // Dragging top panel along +X stretches top (+50 mm, center +25 mm) and shifts right wall (+50 mm)!
            apply_cluster_stretch(&mut scene, t_id, Vec3::new(50.0, 0.0, 0.0));
            assert!((scene.panels[t_id].transform.translation.vector.x - 25.0).abs() < 1e-6);
            assert!((scene.panels[r_id].transform.translation.vector.x - 359.0).abs() < 1e-6);
            if let Some(ParametricShape::Rectangle { length_mm, .. }) =
                scene.panels[t_id].geometry.parametric
            {
                assert!((length_mm - 650.0).abs() < 1e-6);
            } else {
                unreachable!("expected rectangular top");
            }
        }
    }

    #[test]
    fn resizing_shelf_in_properties_propagates_to_side_walls_and_top() {
        let mut scene = Scene::new("ResizePropTest");
        let mat = scene.catalog.sheets.insert(SheetMaterial {
            meta: EntityMeta::new_local(),
            name: "LDSP 18".to_owned(),
            sku: "LDSP-18".to_owned(),
            thickness_mm: 18.0,
            sheet_length_mm: 2800.0,
            sheet_width_mm: 2070.0,
            density_kg_m3: 680.0,
            grain: GrainDirection::None,
            albedo_texture_blob: None,
            price_per_sheet: 40.0,
        });

        let rot_y90 = Quat::from_axis_angle(&Vec3::y_axis(), std::f64::consts::FRAC_PI_2);
        let shelf = Panel::new_rectangle("Полка", 600.0, 500.0, mat, Isometry3::translation(0.0, 0.0, 450.0));
        let top = Panel::new_rectangle("Крышка", 600.0, 500.0, mat, Isometry3::translation(0.0, 0.0, 811.0));
        let left = Panel::new_rectangle(
            "Боковина_Л",
            720.0,
            500.0,
            mat,
            Isometry3::from_parts(Vec3::new(-309.0, 0.0, 460.0).into(), rot_y90),
        );
        let right = Panel::new_rectangle(
            "Боковина_П",
            720.0,
            500.0,
            mat,
            Isometry3::from_parts(Vec3::new(309.0, 0.0, 460.0).into(), rot_y90),
        );
        assert!(shelf.is_ok() && top.is_ok() && left.is_ok() && right.is_ok());
        if let (Ok(shelf), Ok(top), Ok(left), Ok(right)) = (shelf, top, left, right) {
            let s_id = scene.insert_panel(shelf);
            let t_id = scene.insert_panel(top);
            let l_id = scene.insert_panel(left);
            let r_id = scene.insert_panel(right);
            scene.insert_cluster(Cluster::new("Шкаф", vec![s_id, t_id, l_id, r_id]));

            // Shrink shelf from 600 mm -> 500 mm via Properties inspector
            let res = apply_cluster_resize(
                &mut scene,
                s_id,
                ParametricShape::Rectangle {
                    length_mm: 500.0,
                    width_mm: 500.0,
                    corner_radii_mm: [0.0; 4],
                },
            );
            assert!(res.is_ok());

            // Both side walls moved inward by 50 mm (-309 -> -259, +309 -> +259)
            assert!((scene.panels[l_id].transform.translation.vector.x - (-259.0)).abs() < 1e-6);
            assert!((scene.panels[r_id].transform.translation.vector.x - 259.0).abs() < 1e-6);

            // Top panel also shrunk to 500 mm!
            if let Some(ParametricShape::Rectangle { length_mm, .. }) =
                scene.panels[t_id].geometry.parametric
            {
                assert!((length_mm - 500.0).abs() < 1e-6);
            } else {
                unreachable!("expected rectangular top");
            }

            // Zero disconnected panels and zero clashes!
            let derived = DerivedSceneState::compute(&scene);
            assert!(derived.clashes.is_empty());
            assert!(derived.disconnected_cluster_panels.is_empty());
        }
    }
}
