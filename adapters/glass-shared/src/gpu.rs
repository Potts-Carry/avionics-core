// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Opens a graphics processor with what it takes to lend textures.

#![allow(unsafe_code, reason = "Vulkan is a C library")]

#[cfg(test)]
mod tests;

use std::ffi::CStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ash::{khr, vk};
use wgpu::hal::vulkan::{Api, CreateDeviceCallback};

use crate::SharedError;

/// What the device must have beyond what `wgpu` asks for. `wgpu` enables the first where it is
/// there, and never the second.
const EXTENSIONS: [&CStr; 2] = [
    khr::external_memory_win32::NAME,
    khr::external_semaphore_win32::NAME,
];

/// A device that can lend textures to other programs, and is otherwise like any other of `wgpu`.
#[derive(Debug, Clone)]
pub struct SharedGpu {
    /// The instance behind the others.
    pub instance: wgpu::Instance,
    /// The graphics processor.
    pub adapter: wgpu::Adapter,
    /// The device.
    pub device: wgpu::Device,
    /// Its queue.
    pub queue: wgpu::Queue,
    uuid: [u8; 16],
    /// Said once, and never taken back.
    lost: Arc<AtomicBool>,
}

impl SharedGpu {
    /// Opens the fastest graphics processor, with the limits and features that the picture of a
    /// display unit is drawn with anywhere else.
    ///
    /// A driver can hang if a device is opened while another thread that has used one ends. So a
    /// deck opens its device before it listens for a cockpit, since each link has threads that end
    /// with it, and stops listening before it opens a new one.
    ///
    /// # Errors
    ///
    /// When there is none for Vulkan, its driver cannot lend textures, or it does not open.
    pub fn open_blocking() -> Result<Self, SharedError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..wgpu::RequestAdapterOptions::default()
        });
        let adapter = pollster::block_on(adapter)?;
        let uuid = uuid_of(&adapter)?;
        let (device, queue) = device_of(&adapter)?;
        // Without this `wgpu` ends the program.
        device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
            tracing::error!(%error, "the graphics processor reports an error");
        }));
        // Nor does it tell of this in any other way.
        let lost = Arc::new(AtomicBool::new(false));
        let is_lost = Arc::clone(&lost);
        device.set_device_lost_callback(move |reason, why| {
            is_lost.store(true, Ordering::Relaxed);
            tracing::warn!(?reason, why, "the graphics processor is gone");
        });
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            uuid,
            lost,
        })
    }

    /// Whether the device is gone. Nothing that is drawn after that arrives.
    pub(crate) fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Which graphics processor it is. Another program can open the textures only on the one
    /// with the same number, which Vulkan and OpenGL both tell.
    #[must_use]
    pub const fn uuid(&self) -> [u8; 16] {
        self.uuid
    }
}

/// The number of the graphics processor, if it can lend textures.
fn uuid_of(adapter: &wgpu::Adapter) -> Result<[u8; 16], SharedError> {
    // SAFETY: nothing of it is destroyed here.
    let raw = unsafe { adapter.as_hal::<Api>() }.ok_or(SharedError::Lacks("Vulkan"))?;
    let can = raw.physical_device_capabilities();
    let shared = raw.shared_instance();
    if can
        .properties()
        .api_version
        .min(shared.instance_api_version())
        < vk::API_VERSION_1_1
    {
        return Err(SharedError::Lacks("Vulkan 1.1"));
    }
    if let Some(lacks) = EXTENSIONS.iter().find(|name| !can.supports_extension(name)) {
        return Err(SharedError::Lacks(lacks.to_str().unwrap_or("an extension")));
    }
    let mut id = vk::PhysicalDeviceIDProperties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut id);
    // SAFETY: the instance made this physical device, and both have Vulkan 1.1, in which this
    // function and this structure are.
    unsafe {
        shared
            .raw_instance()
            .get_physical_device_properties2(raw.raw_physical_device(), &mut properties);
    }
    Ok(id.device_uuid)
}

/// Opens `adapter`, which has all of [`EXTENSIONS`].
fn device_of(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), SharedError> {
    let limits = wgpu::Limits::default()
        .using_resolution(adapter.limits())
        .or_worse_values_from(&adapter.limits());
    let wanted = wgpu::DeviceDescriptor {
        label: Some("shared device"),
        // The map engine times its work with it.
        required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        required_limits: limits,
        ..wgpu::DeviceDescriptor::default()
    };
    let add: Box<CreateDeviceCallback<'_>> = Box::new(|with| {
        for name in EXTENSIONS {
            if !with.extensions.contains(&name) {
                with.extensions.push(name);
            }
        }
    });
    let opened = {
        // SAFETY: nothing of it is destroyed here.
        let raw = unsafe { adapter.as_hal::<Api>() }.ok_or(SharedError::Lacks("Vulkan"))?;
        // SAFETY: the features and limits are those of the adapter. Only extensions are added,
        // which the adapter has, and nothing is taken away.
        unsafe {
            raw.open_with_callback(
                wanted.required_features,
                &wanted.required_limits,
                &wanted.memory_hints,
                Some(add),
            )
        }
        .map_err(|error| SharedError::Open(error.to_string()))?
    };
    // SAFETY: it was just opened from this adapter, with the features that are named.
    unsafe { adapter.create_device_from_hal::<Api>(opened, &wanted) }
        .map_err(|error| SharedError::Open(error.to_string()))
}
