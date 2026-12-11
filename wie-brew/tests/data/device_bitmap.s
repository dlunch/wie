@ Assemble for armv5te and link .text at zero as a flat binary.
.syntax unified
.arch armv5te
.arm
.text
.global entry

entry:
    adr r3, entry
    ldr r1, [r3, #-8]
    cmp r1, #0x10000
    movne r0, #4
    bxne lr
    adr r1, module
    str r1, [r2]
    adr r2, module_table
    str r2, [r1]
    adr r3, release
    add r3, r3, #1
    str r3, [r2, #4]
    adr r3, create
    str r3, [r2, #8]
    mov r0, #0
    bx lr

create:
    cmp r2, #1
    movne r0, #1
    bxne lr
    adr r0, applet
    str r0, [r3]
    str r1, [r0, #4]
    adr r2, applet_table
    str r2, [r0]
    adr r3, release
    add r3, r3, #1
    str r3, [r2, #4]
    adr r3, handle_event
    str r3, [r2, #8]
    mov r0, #0
    bx lr

handle_event:
    push {r4, r5, r6, lr}
    cmp r1, #0
    bne handled
    @ The start event provides the display. Write one pixel through the device bitmap's IDIB and update.
    mov r5, r0
    ldr r4, [r3, #8]
    mov r0, r4
    adr r1, bitmap
    ldr ip, [r0]
    ldr ip, [ip, #64]
    blx ip
    ldr r0, bitmap
    ldr r1, dib_id
    adr r2, dib
    ldr ip, [r0]
    ldr ip, [ip, #8]
    blx ip
    ldr r0, dib
    ldr r1, [r0, #8]
    mov r2, #0xf800
    strh r2, [r1]
    mov r0, r4
    mov r1, #0
    ldr ip, [r0]
    ldr ip, [ip, #28]
    blx ip
    ldr r0, [r5, #4]
    mov r1, #0
    ldr ip, [r0]
    ldr ip, [ip, #24]
    blx ip
handled:
    mov r0, #1
    pop {r4, r5, r6, pc}

.thumb
.balign 4
release:
    movs r0, #0
    bx lr
.balign 4
module:       .space 4
module_table: .space 16
applet:       .space 8
applet_table: .space 12
bitmap:       .space 4
dib:          .space 4
dib_id:       .word 0x01001045
