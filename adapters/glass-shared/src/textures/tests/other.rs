// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The other program: a device of its own that has nothing but the numbers.

#![allow(unsafe_code, reason = "Vulkan and Windows are C libraries")]

use std::ffi::c_void;
use std::mem::ManuallyDrop;

use ash::{khr, vk};
use wgpu::hal::vulkan::Api;

use crate::{Lent, SharedGpu};

const LONGEST_NS: u64 = 5_000_000_000;

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn GetProcessHandleCount(process: *mut c_void, count: *mut u32) -> i32;
    fn GetHandleInformation(handle: *mut c_void, flags: *mut u32) -> i32;
}

/// How many handles this process has open.
pub(super) fn open_handles() -> u32 {
    let mut count = 0;
    // SAFETY: it takes nothing and always succeeds.
    let here = unsafe { GetCurrentProcess() };
    // SAFETY: there is room for one number.
    assert_ne!(unsafe { GetProcessHandleCount(here, &raw mut count) }, 0);
    count
}

pub(super) fn is_open(handle: u64) -> bool {
    let handle = std::ptr::without_provenance_mut(handle as usize);
    let mut flags = 0;
    // SAFETY: there is room for one number, and Windows looks the handle up.
    unsafe { GetHandleInformation(handle, &raw mut flags) != 0 }
}

/// How much of the graphics processor's memory this program has, bytes.
pub(super) fn taken_memory(gpu: &SharedGpu) -> u64 {
    // SAFETY: nothing of it is destroyed here.
    let raw = unsafe { gpu.adapter.as_hal::<Api>() }.unwrap();
    let can = raw.physical_device_capabilities();
    assert!(can.supports_extension(ash::ext::memory_budget::NAME));
    let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
    let mut memory = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budget);
    // SAFETY: the instance made this physical device, which has the extension.
    unsafe {
        raw.shared_instance()
            .raw_instance()
            .get_physical_device_memory_properties2(raw.raw_physical_device(), &mut memory);
    }
    budget.heap_usage.iter().sum()
}

pub(super) struct Other {
    /// It stays open to the end of the program, since what is made on it is not destroyed, and a
    /// device may only be closed when nothing of it is left.
    pub(super) gpu: ManuallyDrop<SharedGpu>,
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    family: u32,
}

pub(super) struct Opened {
    image: vk::Image,
    semaphore: vk::Semaphore,
}

impl Other {
    pub(super) fn new() -> Self {
        let gpu = ManuallyDrop::new(SharedGpu::open_blocking().unwrap());
        // SAFETY: nothing of it is destroyed in these tests; it lasts as long as `gpu`.
        let hal = unsafe { gpu.device.as_hal::<Api>() }.unwrap();
        let (instance, physical) = (
            hal.shared_instance().raw_instance(),
            hal.raw_physical_device(),
        );
        let (instance, device) = (instance.clone(), hal.raw_device().clone());
        let (queue, family) = (hal.raw_queue(), hal.queue_family_index());
        drop(hal);
        Self {
            gpu,
            instance,
            physical,
            device,
            queue,
            family,
        }
    }

    /// Opens a texture as the simulator does. What it makes is left to the end of the test.
    pub(super) fn open(&self, lent: Lent, [width, height]: [u32; 2]) -> Opened {
        let kind = vk::ExternalMemoryHandleTypeFlags::OPAQUE_WIN32;
        let mut outside = vk::ExternalMemoryImageCreateInfo::default().handle_types(kind);
        let image = vk::ImageCreateInfo::default()
            .flags(vk::ImageCreateFlags::MUTABLE_FORMAT)
            .image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .extent(vk::Extent3D {
                width,
                height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .usage(
                vk::ImageUsageFlags::COLOR_ATTACHMENT
                    | vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_SRC,
            )
            .push_next(&mut outside);
        // SAFETY: it is made as the one it is to be.
        let image = unsafe { self.device.create_image(&image, None) }.unwrap();
        // SAFETY: it was just made.
        let needs = unsafe { self.device.get_image_memory_requirements(image) };
        assert_eq!(needs.size, lent.bytes);
        let near = self.memory(
            needs.memory_type_bits,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        );
        let mut import = vk::ImportMemoryWin32HandleInfoKHR::default()
            .handle_type(kind)
            .handle(lent.memory as isize);
        let mut alone = vk::MemoryDedicatedAllocateInfo::default().image(image);
        let memory = vk::MemoryAllocateInfo::default()
            .allocation_size(lent.bytes)
            .memory_type_index(near)
            .push_next(&mut import)
            .push_next(&mut alone);
        // SAFETY: the handle is open, and the device has the extension.
        let memory = unsafe { self.device.allocate_memory(&memory, None) }.unwrap();
        // SAFETY: they belong together.
        unsafe { self.device.bind_image_memory(image, memory, 0) }.unwrap();
        // SAFETY: nothing is asked of it.
        let semaphore = unsafe { self.device.create_semaphore(&Default::default(), None) }.unwrap();
        let import = vk::ImportSemaphoreWin32HandleInfoKHR::default()
            .semaphore(semaphore)
            .handle_type(vk::ExternalSemaphoreHandleTypeFlags::OPAQUE_WIN32)
            .handle(lent.semaphore as isize);
        let semaphores = khr::external_semaphore_win32::Device::new(&self.instance, &self.device);
        // SAFETY: the handle is open, the semaphore new, and the device has the extension.
        unsafe { semaphores.import_semaphore_win32_handle(&import) }.unwrap();
        Opened { image, semaphore }
    }

    fn memory(&self, bits: u32, wanted: vk::MemoryPropertyFlags) -> u32 {
        // SAFETY: the instance made this physical device.
        let has = unsafe {
            self.instance
                .get_physical_device_memory_properties(self.physical)
        };
        let kinds = has.memory_types_as_slice().iter();
        let kind = kinds
            .enumerate()
            .position(|(at, kind)| bits & (1 << at) != 0 && kind.property_flags.contains(wanted));
        kind.unwrap() as u32
    }

    /// Waits on the semaphore, takes the image over, and reads it.
    pub(super) fn read(&self, opened: &Opened, [width, height]: [u32; 2]) -> Vec<u8> {
        let size = u64::from(width * height * 4);
        let buffer = vk::BufferCreateInfo::default()
            .size(size)
            .usage(vk::BufferUsageFlags::TRANSFER_DST);
        // SAFETY: a plain buffer.
        let buffer = unsafe { self.device.create_buffer(&buffer, None) }.unwrap();
        // SAFETY: it was just made.
        let needs = unsafe { self.device.get_buffer_memory_requirements(buffer) };
        let seen = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let memory = vk::MemoryAllocateInfo::default()
            .allocation_size(needs.size)
            .memory_type_index(self.memory(needs.memory_type_bits, seen));
        // SAFETY: the size and the kind are those the buffer asks for.
        let memory = unsafe { self.device.allocate_memory(&memory, None) }.unwrap();
        // SAFETY: they were made for each other.
        unsafe { self.device.bind_buffer_memory(buffer, memory, 0) }.unwrap();
        let pool = vk::CommandPoolCreateInfo::default().queue_family_index(self.family);
        // SAFETY: the family is the one of the queue.
        let pool = unsafe { self.device.create_command_pool(&pool, None) }.unwrap();
        self.copy(opened, buffer, (pool, [width, height]));
        // SAFETY: the memory is for the host to see, and nothing has mapped it.
        let bytes = unsafe { self.device.map_memory(memory, 0, size, Default::default()) }.unwrap();
        // SAFETY: that many bytes are mapped, and the copy is over.
        let read = unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), size as usize) };
        read.to_vec()
    }

    fn copy(
        &self,
        opened: &Opened,
        buffer: vk::Buffer,
        (pool, [width, height]): (vk::CommandPool, [u32; 2]),
    ) {
        let wanted = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool)
            .command_buffer_count(1);
        // SAFETY: the pool is new.
        let commands = unsafe { self.device.allocate_command_buffers(&wanted) }.unwrap()[0];
        // SAFETY: they are new.
        unsafe {
            self.device
                .begin_command_buffer(commands, &Default::default())
        }
        .unwrap();
        let taken = vk::ImageMemoryBarrier::default()
            .image(opened.image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            })
            .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_EXTERNAL)
            .dst_queue_family_index(self.family)
            .dst_access_mask(vk::AccessFlags::TRANSFER_READ);
        let stage = vk::PipelineStageFlags::TRANSFER;
        // SAFETY: the commands are being recorded, and the image is of this device.
        unsafe {
            self.device.cmd_pipeline_barrier(
                commands,
                stage,
                stage,
                Default::default(),
                &[],
                &[],
                &[taken],
            );
        }
        let all = vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            })
            .image_extent(vk::Extent3D {
                width,
                height,
                depth: 1,
            });
        // SAFETY: the same, and the buffer has room for all of it.
        unsafe {
            self.device.cmd_copy_image_to_buffer(
                commands,
                opened.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                buffer,
                &[all],
            );
        }
        // SAFETY: they are being recorded.
        unsafe { self.device.end_command_buffer(commands) }.unwrap();
        // SAFETY: nothing is asked of it.
        let fence = unsafe { self.device.create_fence(&Default::default(), None) }.unwrap();
        let (semaphores, stages, all) = ([opened.semaphore], [stage], [commands]);
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(&semaphores)
            .wait_dst_stage_mask(&stages)
            .command_buffers(&all);
        // SAFETY: all of it is of this device, and only this thread uses its queue.
        unsafe { self.device.queue_submit(self.queue, &[submit], fence) }.unwrap();
        // SAFETY: the fence was just submitted.
        unsafe { self.device.wait_for_fences(&[fence], true, LONGEST_NS) }.unwrap();
    }
}
