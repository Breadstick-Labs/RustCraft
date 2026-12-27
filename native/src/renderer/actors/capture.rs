//! A fixed-rate shot has no local peer and no between-packet translation.
//! Draw it in order without consuming network skin slots or offset uniforms.
use super::*;
use anyhow::{Result, ensure};

type Mesh = Option<(wgpu::Buffer, u32)>;

#[derive(Default)]
pub(super) struct Cast {
    gait: Vec<Gait>,
    pub(super) motion: HashMap<u64, CreaturePose>,
    poses: Vec<([f32; 3], f32)>,
    meshes: Vec<Mesh>,
    written: usize,
    bytes: u64,
}

impl Cast {
    fn flush(
        &mut self,
        vertices: &mut Vec<Vertex>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: u64,
    ) -> Result<()> {
        if vertices.is_empty() {
            return Ok(());
        }
        let bytes = std::mem::size_of_val(vertices.as_slice()) as u64;
        let size = bytes.next_power_of_two();
        ensure!(
            size <= device.limits().max_buffer_size,
            "Actor batch needs {size} bytes, above this GPU's buffer limit"
        );
        if self.meshes.len() == self.written {
            self.meshes.push(None);
        }
        let mesh = &mut self.meshes[self.written];
        self.bytes = self
            .bytes
            .saturating_add(mesh.as_ref().map_or(size, |(b, _)| b.size().max(size)));
        ensure!(
            self.bytes <= budget,
            "Visible actor geometry exceeds the remaining Studio budget (about {} MiB). Hide distant actors or raise RUSTCRAFT_STUDIO_MEMORY_MIB if memory permits.",
            budget.div_ceil(1 << 20)
        );
        super::super::upload_mesh(mesh, vertices, device, queue);
        vertices.clear();
        self.written += 1;
        Ok(())
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &Pipelines) {
        pass.set_pipeline(&pipelines.actors);
        for (buffer, count) in self.meshes.iter().flatten() {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
    }
}

impl Actors {
    // Record all simultaneous breaks without evicting an earlier one from
    // the interactive effects queue. Use the light before the terrain edit.
    pub(in crate::renderer) fn capture_effects(
        &mut self,
        device: &wgpu::Device,
        columns: &Columns,
        effects: &[([i32; 3], rustcraft_voxel::Block)],
        tick: u64,
        budget: u64,
    ) -> Result<u64> {
        self.bursts.retain(|b| b.active(tick));
        let (mut heap, mut chips) = (0u64, 0u64);
        for burst in &self.bursts {
            let (retained, upload) = burst.capture_bytes();
            heap += retained;
            chips += upload;
        }
        for &(cell, block) in effects {
            let burst = Burst::new(cell, block, tick, None, columns);
            let (retained, upload) = burst.capture_bytes();
            heap += retained;
            chips += upload;
            ensure!(
                heap + chips <= budget,
                "Debris exceeds the Studio memory budget. Stagger the breaks or raise RUSTCRAFT_STUDIO_MEMORY_MIB."
            );
            self.bursts.push_back(burst);
        }
        // The GPU upload path allocates nothing for an empty mesh.
        let buffer = if chips == 0 {
            0
        } else {
            chips.next_power_of_two()
        };
        ensure!(
            buffer <= device.limits().max_buffer_size,
            "Debris exceeds the GPU buffer limit. Stagger the breaks."
        );
        budget.checked_sub(heap + chips + buffer)
            .ok_or_else(|| anyhow::anyhow!("Debris exceeds the Studio memory budget. Stagger the breaks or raise RUSTCRAFT_STUDIO_MEMORY_MIB."))
    }

    // A seek needs the same gait, heading and first-seen model order, but
    // none of the large avatar, shadow or item meshes for unexposed frames.
    pub(in crate::renderer) fn skip_frame(
        &mut self,
        device: &wgpu::Device,
        columns: &Columns,
        frame: ActorFrame<'_>,
    ) {
        self.rides.sample(&frame, frame.entities.len(), 1.);
        self.capture
            .gait
            .resize_with(frame.peers.len(), Gait::default);
        for (gait, peer) in self.capture.gait.iter_mut().zip(frame.peers) {
            gait.sample(peer.session, peer.epoch, peer.feet, 1.);
        }
        self.fireflies.update(&frame, columns);
        self.contacts.clear();
        self.begin_entities();
        for entity in frame.entities {
            if let Some(key) = CreatureModel::of(entity) {
                self.instance_creature(None, device, columns, &frame, entity, key);
            } else {
                let pos = match entity.body {
                    Body::Drop(_) => collections::pose(entity.at, entity.id, frame.tick).0,
                    Body::ShulkerBullet { .. } => entity.at,
                    _ => continue,
                };
                let (motion, _) =
                    Motion::pickup(self.previous_motion.get(&entity.id).copied(), pos);
                self.motion.insert(entity.id, motion);
            }
        }
        for (_, model) in spawners::nearby(&frame) {
            self.herd(device, model);
        }
        // Apply the same idle budget during a seek and continuous play.
        // Evicted layers rejoin the cast in first-seen order.
        self.retain_models();
    }

    // Sample movement exactly once. A pack wipe can draw this pose twice.
    // Both casts read the same previous_motion and write the same next one.
    pub(in crate::renderer) fn capture_pose(&mut self, peers: &[crate::renderer::Peer]) {
        self.capture.gait.resize_with(peers.len(), Gait::default);
        self.capture.poses.clear();
        self.capture.motion.clear();
        for (gait, peer) in self.capture.gait.iter_mut().zip(peers) {
            self.capture
                .poses
                .push(gait.sample(peer.session, peer.epoch, peer.feet, 1.));
        }
        self.begin_entities();
    }

    // Keep the original first-seen draw order even if the first encounter
    // with a model was on a frame skipped during a seek.
    pub(in crate::renderer) fn capture_style(&mut self, device: &wgpu::Device, ornate: bool) {
        if self.ornate != ornate {
            self.ornate = ornate;
            for (&key, herd) in &mut self.creature_models {
                let (model, fit, count, indexed) = herd.alternate.take().unwrap_or_else(|| {
                    let fresh = Herd::new(device, key, ornate);
                    (fresh.model, fresh.fit, fresh.count, fresh.indexed)
                });
                herd.alternate = Some((
                    std::mem::replace(&mut herd.model, model),
                    std::mem::replace(&mut herd.fit, fit),
                    std::mem::replace(&mut herd.count, count),
                    std::mem::replace(&mut herd.indexed, indexed),
                ));
                herd.instances.clear();
            }
        }
    }

    pub(in crate::renderer) fn capture_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        columns: &Columns,
        layers: &[u32],
        budget: u64,
        frame: ActorFrame<'_>,
    ) -> Result<()> {
        self.rides.sample(&frame, frame.entities.len(), 1.);
        let limit = device.limits().max_buffer_size;
        let cages = spawners::nearby(&frame);
        self.contacts.clear();
        let mut vertices = std::mem::take(&mut self.actor_vertices);
        vertices.clear();
        self.capture.written = 0;
        self.capture.bytes = 0;
        // Flush only between whole models, keeping CPU staging small and
        // every vertex_index-based quad aligned at the start of a draw.
        let chunk = (4 << 20) / std::mem::size_of::<Vertex>();
        ensure!(frame.peers.len() == layers.len(), "missing player costume");
        for (i, (peer, &layer)) in frame.peers.iter().zip(layers).enumerate() {
            let (last, stride) = self.capture.poses[i];
            let start = vertices.len();
            let seat = frame
                .shot_seats
                .and_then(|cast| cast.players.get(&i))
                .and_then(|binding| self.rides.assigned(binding));
            if let Some((ride, index)) = seat {
                avatars::rider::craft(
                    &mut vertices,
                    peer,
                    layer,
                    ride.view,
                    index,
                    ride.stroke.angles(),
                    ride.rail,
                );
            } else if peer.gesture.bed.is_none() && last != peer.feet {
                avatars::append_explorer(
                    &mut vertices,
                    peer,
                    layer,
                    stride,
                    peer.yaw,
                    false,
                    Some(frame.tick),
                );
            } else {
                avatars::append_peer(&mut vertices, peer, layer, stride);
            }
            if let Some((head, _)) = peer.gesture.bed {
                columns.illuminate(&mut vertices[start..], head.map(|v| v as f32 + 0.5));
            } else {
                columns.illuminate(&mut vertices[start..], peer.feet);
                if seat.is_none() {
                    self.contacts.add(frame.world, peer.feet, last, 0.44);
                }
            }
            if vertices.len() >= chunk {
                self.capture.flush(&mut vertices, device, queue, budget)?;
            }
        }
        for entity in frame.entities {
            self.append_entity(&mut vertices, device, columns, &frame, entity, false);
            if vertices.len() >= chunk {
                self.capture.flush(&mut vertices, device, queue, budget)?;
            }
        }
        self.fireflies.update(&frame, columns);
        self.fireflies
            .draw(&mut motes::Dust::new(&mut vertices, &frame));
        spawners::relics(&mut vertices, &frame, self.ornate);
        self.capture.bytes += self.channels(&mut vertices, &frame, device, queue);
        for (center, kind) in cages {
            self.preview(device, columns, kind, center, frame.tick);
        }
        crate::ending::mesh_with_style(
            &mut vertices,
            frame.encounter,
            frame.world.seed(),
            self.ornate,
        );
        crate::field_art::mesh(
            &mut vertices,
            frame.furnishings,
            frame.world,
            frame.listener,
            frame.tick,
            |out, p| columns.illuminate(out, p),
        );
        self.capture.flush(&mut vertices, device, queue, budget)?;
        self.capture.meshes.truncate(self.capture.written);
        self.actor_vertices = vertices;
        let contacts = self.contacts.buffer_size();
        ensure!(
            contacts <= limit && self.capture.bytes.saturating_add(contacts) <= budget,
            "Actor contact shadows need {contacts} more bytes. Reduce the visible cast or check the GPU and Studio budgets."
        );
        // Include all auxiliary instances (equipment, harnesses,
        // illusions and cages). One actor need not mean one transform.
        self.retain_models();
        let count = self
            .creature_models
            .values()
            .try_fold(0usize, |count, h| count.checked_add(h.instances.len()))
            .ok_or_else(|| anyhow::anyhow!("Too many creature layers"))?;
        let meshes: u64 = self.creature_models.values().map(Herd::bytes).sum();
        let poses = self.capture.motion.capacity() as u64
            * std::mem::size_of::<(u64, CreaturePose)>() as u64;
        let reserved = self
            .capture
            .bytes
            .saturating_add(contacts)
            .saturating_add(poses)
            .saturating_add(meshes);
        let instances = transform_bytes(count, limit, budget.saturating_sub(reserved))?;
        ensure!(
            reserved <= budget,
            "The visible cast needs {reserved} bytes, with {budget} available."
        );
        if instances > self.instance_buffer.size() {
            self.instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Studio creature transforms"),
                size: instances,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.contacts.upload(device, queue);
        self.upload_instances(queue);
        self.upload_chips(device, queue, frame.tick);
        Ok(())
    }
}

fn transform_bytes(count: usize, limit: u64, budget: u64) -> Result<u64> {
    let instances = (count as u64).saturating_mul(std::mem::size_of::<Instance>() as u64);
    ensure!(
        instances <= limit && count <= u32::MAX as usize,
        "Creature transforms need {instances} bytes. This GPU supports {limit} per buffer."
    );
    // One CPU staging vector and one vertex buffer for the draw.
    ensure!(
        instances <= budget / 2,
        "Creature transforms need {instances} bytes twice, with {budget} available. Reduce the visible cast or raise RUSTCRAFT_STUDIO_MEMORY_MIB if memory permits."
    );
    Ok(instances)
}

#[test]
fn capacity_counts_all_armor_slots_and_cages_before_upload() {
    let bytes = INSTANCE_LIMIT as u64 * 64;
    assert_eq!(
        transform_bytes(INSTANCE_LIMIT, bytes, 2 * bytes).unwrap(),
        bytes
    );
    assert!(transform_bytes(INSTANCE_LIMIT, bytes - 1, 2 * bytes).is_err());
    assert!(transform_bytes(INSTANCE_LIMIT, bytes, 2 * bytes - 1).is_err());
    assert!(transform_bytes(usize::MAX, u64::MAX, u64::MAX).is_err());
}
