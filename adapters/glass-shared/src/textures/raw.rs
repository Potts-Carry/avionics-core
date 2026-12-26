// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One image of Vulkan with memory and a semaphore that another program can open.

#![allow(unsafe_code, reason = "Vulkan is a C library")]

use std::os::windows::io::{FromRawHandle, OwnedHandle};

use ash::{khr, vk};
use wgpu::hal::vulkan::Api;

use crate::SharedError;

/// The bytes that OpenGL knows as `RGBA8`.
const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
/// The kinds of handle that OpenGL can open.
const MEMORY: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::OPAQUE_WIN32;
const SEMAPHORE: vk::ExternalSemaphoreHandleTypeFlags =
    vk::ExternalSemaphoreHandleTypeFlags::OPAQUE_WIN32;
const TILING: vk::ImageTiling = vk::ImageTiling::OPTIMAL;
/// The unit is drawn into it, and it can be read.
const USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::COLOR_ATTACHMENT.as_raw()
        | vk::ImageUsageFlags::SAMPLED.as_raw()
        | vk::ImageUsageFlags::TRANSFER_SRC.as_raw(),
);
/// So that the views may have another format, the one with the curve of sRGB.
const FLAGS: vk::ImageCreateFlags = vk::ImageCreateFlags::MUTABLE_FORMAT;

/// What is destroyed together, once nothing uses the image any more.
pub(super) struct Raw {
    device: ash::Device,
    pub(super) image: vk::Image,
    memory: vk::DeviceMemory,
    pub(super) semaphore: vk::Semaphore,
}

/// What another program opens [`Raw`] with. The handles are closed in the end.
pub(super) struct Handles {
    pub(super) bytes: u64,
    pub(super) memory: OwnedHandle,
    pub(super) semaphore: OwnedHandle,
}

impl Drop for Raw {
    fn drop(&mut self) {
        // SAFETY: the owner drops this only once the graphics processor has done with it, and
        // before the device. What was never made is null, which is ignored.
        unsafe { self.device.destroy_semaphore(self.semaphore, None) }
        // SAFETY: the same.
        unsafe { self.device.destroy_image(self.image, None) }
        // SAFETY: the same, and the image in it is gone.
        unsafe { self.device.free_memory(self.memory, None) }
    }
}

fn failed(why: vk::Result) -> SharedError {
    SharedError::Texture(why.to_string())
}

/// Makes one image of `size` on `device`, which has the extensions for it.
pub(super) fn make(device: &wgpu::Device, size: [u32; 2]) -> Result<(Raw, Handles), SharedError> {
    // SAFETY: nothing of it is destroyed here.
    let hal = unsafe { device.as_hal::<Api>() }.ok_or(SharedError::Lacks("Vulkan"))?;
    let instance = hal.shared_instance().raw_instance();
    let physical = hal.raw_physical_device();
    can_lend(instance, physical)?;
    let mut raw = Raw {
        device: hal.raw_device().clone(),
        image: vk::Image::null(),
        memory: vk::DeviceMemory::null(),
        semaphore: vk::Semaphore::null(),
    };
    let bytes = raw.fill(instance, physical, size)?;
    let memory = khr::external_memory_win32::Device::new(instance, &raw.device);
    let of_memory = vk::MemoryGetWin32HandleInfoKHR::default()
        .memory(raw.memory)
        .handle_type(MEMORY);
    // SAFETY: the device has this extension, and the memory was made to be exported so.
    let memory = unsafe { memory.get_memory_win32_handle(&of_memory) }.map_err(failed)?;
    // SAFETY: the handle is new, and nobody else closes it.
    let memory = unsafe { OwnedHandle::from_raw_handle(pointer(memory)) };
    let semaphore = khr::external_semaphore_win32::Device::new(instance, &raw.device);
    let of_semaphore = vk::SemaphoreGetWin32HandleInfoKHR::default()
        .semaphore(raw.semaphore)
        .handle_type(SEMAPHORE);
    // SAFETY: the device has this extension, and the semaphore was made to be exported so.
    let semaphore =
        unsafe { semaphore.get_semaphore_win32_handle(&of_semaphore) }.map_err(failed)?;
    // SAFETY: the handle is new, and nobody else closes it.
    let semaphore = unsafe { OwnedHandle::from_raw_handle(pointer(semaphore)) };
    let handles = Handles {
        bytes,
        memory,
        semaphore,
    };
    Ok((raw, handles))
}

/// Vulkan has handles as numbers, and Windows as pointers that are never followed.
const fn pointer(handle: vk::HANDLE) -> *mut std::ffi::c_void {
    std::ptr::without_provenance_mut(handle.cast_unsigned())
}

/// Asks whether images and semaphores like ours can be exported.
fn can_lend(instance: &ash::Instance, physical: vk::PhysicalDevice) -> Result<(), SharedError> {
    let mut outside = vk::PhysicalDeviceExternalImageFormatInfo::default().handle_type(MEMORY);
    let wanted = vk::PhysicalDeviceImageFormatInfo2::default()
        .format(FORMAT)
        .ty(vk::ImageType::TYPE_2D)
        .tiling(TILING)
        .usage(USAGE)
        .flags(FLAGS)
        .push_next(&mut outside);
    let mut image = vk::ExternalImageFormatProperties::default();
    let mut found = vk::ImageFormatProperties2::default().push_next(&mut image);
    // SAFETY: the instance has Vulkan 1.1, which was looked at when the device was opened.
    unsafe { instance.get_physical_device_image_format_properties2(physical, &wanted, &mut found) }
        .map_err(failed)?;
    let can = image.external_memory_properties.external_memory_features;
    if !can.contains(vk::ExternalMemoryFeatureFlags::EXPORTABLE) {
        return Err(SharedError::Lacks("images that can be exported"));
    }
    let wanted = vk::PhysicalDeviceExternalSemaphoreInfo::default().handle_type(SEMAPHORE);
    let mut found = vk::ExternalSemaphoreProperties::default();
    // SAFETY: the same.
    unsafe {
        instance.get_physical_device_external_semaphore_properties(physical, &wanted, &mut found);
    }
    let can = found.external_semaphore_features;
    if !can.contains(vk::ExternalSemaphoreFeatureFlags::EXPORTABLE) {
        return Err(SharedError::Lacks("semaphores that can be exported"));
    }
    Ok(())
}

impl Raw {
    /// Makes all of it, and says how large the memory is.
    fn fill(
        &mut self,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        [width, height]: [u32; 2],
    ) -> Result<u64, SharedError> {
        let mut outside = vk::ExternalMemoryImageCreateInfo::default().handle_types(MEMORY);
        let image = vk::ImageCreateInfo::default()
            .flags(FLAGS)
            .image_type(vk::ImageType::TYPE_2D)
            .format(FORMAT)
            .extent(vk::Extent3D {
                width,
                height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(TILING)
            .usage(USAGE)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .push_next(&mut outside);
        // SAFETY: the device can make such an image, as `can_lend` has asked.
        self.image = unsafe { self.device.create_image(&image, None) }.map_err(failed)?;
        // SAFETY: the image was just made.
        let needs = unsafe { self.device.get_image_memory_requirements(self.image) };
        // SAFETY: the instance made this physical device.
        let has = unsafe { instance.get_physical_device_memory_properties(physical) };
        let near = vk::MemoryPropertyFlags::DEVICE_LOCAL;
        let kind = has.memory_types_as_slice().iter().zip(0_u32..);
        let (_, kind) = kind
            .into_iter()
            .find(|(kind, place)| {
                needs.memory_type_bits & (1 << place) != 0 && kind.property_flags.contains(near)
            })
            .ok_or(SharedError::Lacks("memory for an image"))?;
        let mut export = vk::ExportMemoryAllocateInfo::default().handle_types(MEMORY);
        let mut alone = vk::MemoryDedicatedAllocateInfo::default().image(self.image);
        let memory = vk::MemoryAllocateInfo::default()
            .allocation_size(needs.size)
            .memory_type_index(kind)
            .push_next(&mut export)
            .push_next(&mut alone);
        // SAFETY: the size and the kind are those the image asks for.
        self.memory = unsafe { self.device.allocate_memory(&memory, None) }.map_err(failed)?;
        // SAFETY: both were just made for each other.
        unsafe { self.device.bind_image_memory(self.image, self.memory, 0) }.map_err(failed)?;
        let mut export = vk::ExportSemaphoreCreateInfo::default().handle_types(SEMAPHORE);
        let semaphore = vk::SemaphoreCreateInfo::default().push_next(&mut export);
        // SAFETY: the device can make such a semaphore, as `can_lend` has asked.
        self.semaphore =
            unsafe { self.device.create_semaphore(&semaphore, None) }.map_err(failed)?;
        Ok(needs.size)
    }
}

/// Which way an image goes.
#[derive(Debug, Clone, Copy)]
pub(super) enum Way {
    /// It comes back. What is in it is no longer needed.
    Here,
    /// It is handed over with what is in it.
    There,
}

/// Records that `image` goes this `way`. Both ways end in the layout for reading, which is what
/// `wgpu` believes it has after [`wgpu::TextureUses::RESOURCE`]. `encoder` is for this alone.
pub(super) fn hand(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    image: vk::Image,
    way: Way,
) -> Result<(), SharedError> {
    // SAFETY: nothing of it is destroyed here.
    let hal = unsafe { device.as_hal::<Api>() }.ok_or(SharedError::Lacks("Vulkan"))?;
    let reading = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
    let whole = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    };
    let barrier = vk::ImageMemoryBarrier::default()
        .image(image)
        .subresource_range(whole)
        .new_layout(reading);
    let barrier = match way {
        // From a layout that is not named, what is in it is given up, and then it need not be
        // given back by the other side either.
        Way::Here => barrier
            .old_layout(vk::ImageLayout::UNDEFINED)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE),
        Way::There => barrier
            .old_layout(reading)
            .src_queue_family_index(hal.queue_family_index())
            .dst_queue_family_index(vk::QUEUE_FAMILY_EXTERNAL)
            .src_access_mask(vk::AccessFlags::MEMORY_WRITE),
    };
    let all = vk::PipelineStageFlags::ALL_COMMANDS;
    let record = |encoder: Option<&mut wgpu::hal::vulkan::CommandEncoder>| {
        let encoder = encoder.ok_or(SharedError::Lacks("Vulkan"))?;
        // SAFETY: it is not destroyed or ended here.
        let commands = unsafe { encoder.raw_handle() };
        // SAFETY: `wgpu` is recording these commands on this device, outside of a pass, and the
        // image is one of the device's.
        unsafe {
            hal.raw_device().cmd_pipeline_barrier(
                commands,
                all,
                all,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier],
            );
        }
        Ok(())
    };
    // SAFETY: the encoder is used for nothing else, and the commands are neither ended nor
    // destroyed.
    unsafe { encoder.as_hal_mut::<Api, _, _>(record) }
}

/// Has `queue` signal `semaphore` with the next that is submitted.
pub(super) fn signal(queue: &wgpu::Queue, semaphore: vk::Semaphore) -> Result<(), SharedError> {
    // SAFETY: nothing of it is destroyed here.
    let hal = unsafe { queue.as_hal::<Api>() }.ok_or(SharedError::Lacks("Vulkan"))?;
    hal.add_signal_semaphore(semaphore, None);
    Ok(())
}

/// Gives `raw` to `wgpu` as a texture, which drops it when nothing uses it any more.
pub(super) fn wrap(
    device: &wgpu::Device,
    raw: Raw,
    wanted: &wgpu::TextureDescriptor<'_>,
) -> Result<wgpu::Texture, SharedError> {
    let described = wgpu::hal::TextureDescriptor {
        label: wanted.label,
        size: wanted.size,
        mip_level_count: wanted.mip_level_count,
        sample_count: wanted.sample_count,
        dimension: wanted.dimension,
        format: wanted.format,
        usage: wgpu::TextureUses::COLOR_TARGET
            | wgpu::TextureUses::RESOURCE
            | wgpu::TextureUses::COPY_SRC,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        view_formats: wanted.view_formats.to_vec(),
    };
    let image = raw.image;
    let let_go: wgpu::hal::DropCallback = Box::new(move || drop(raw));
    let texture = {
        // SAFETY: nothing of it is destroyed here.
        let hal = unsafe { device.as_hal::<Api>() }.ok_or(SharedError::Lacks("Vulkan"))?;
        // SAFETY: the image is as described, and its views may have another format. It and its
        // memory stay until the callback.
        unsafe {
            hal.texture_from_raw(
                image,
                &described,
                Some(let_go),
                wgpu::hal::vulkan::TextureMemory::External,
            )
        }
    };
    // SAFETY: it was just made from this device and as described. There is nothing in it yet,
    // and that is what is said.
    let texture = unsafe {
        device.create_texture_from_hal::<Api>(texture, wanted, wgpu::TextureUses::UNINITIALIZED)
    };
    Ok(texture)
}
