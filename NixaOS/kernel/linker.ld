/* NixaOS Bare-Metal ARM64 Kernel Linker Script */
ENTRY(_start)

KERNEL_PHYS_BASE = 0x48000000;

SECTIONS
{
    . = KERNEL_PHYS_BASE;

    __kernel_start = .;

    .text ALIGN(4096) : {
        KEEP(*(.text.boot))
        *(.text .text.*)
    }

    .rodata ALIGN(4096) : {
        *(.rodata .rodata.*)
    }

    .data ALIGN(4096) : {
        *(.data .data.*)
    }

    .bss ALIGN(4096) (NOLOAD) : {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    }

    /* Dedicated 1 MiB kernel boot stack */
    .stack ALIGN(4096) (NOLOAD) : {
        __stack_bottom = .;
        . += 0x100000;
        __stack_top = .;
    }

    __kernel_end = ALIGN(4096);

    /DISCARD/ : {
        *(.comment)
        *(.note*)
        *(.eh_frame*)
    }
}
