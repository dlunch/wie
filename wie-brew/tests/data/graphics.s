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
    @ The start event provides the display. Draw a framed, filled rectangle with IGraphics into an
    @ offscreen bitmap compatible with the device bitmap, blit it to the display and update.
    mov r5, r0
    ldr r4, [r3, #8]
    mov r0, r4
    adr r1, device
    ldr ip, [r0]
    ldr ip, [ip, #64]
    blx ip
    ldr r0, device
    adr r1, offscreen
    mov r2, #4
    mov r3, #4
    ldr ip, [r0]
    ldr ip, [ip, #52]
    blx ip
    ldr r0, [r5, #4]
    ldr r1, graphics_id
    adr r2, graphics
    ldr ip, [r0]
    ldr ip, [ip, #8]
    blx ip
    ldr r6, graphics
    mov r0, r6
    ldr r1, offscreen
    ldr ip, [r0]
    ldr ip, [ip, #152]
    blx ip
    mov r0, r6
    mov r1, #0
    mov r2, #255
    mov r3, #0
    mov ip, #255
    push {ip, lr}
    ldr ip, [r0]
    ldr ip, [ip, #16]
    blx ip
    add sp, sp, #8
    mov r0, r6
    mov r1, #255
    mov r2, #0
    mov r3, #0
    mov ip, #255
    push {ip, lr}
    ldr ip, [r0]
    ldr ip, [ip, #32]
    blx ip
    add sp, sp, #8
    mov r0, r6
    mov r1, #1
    ldr ip, [r0]
    ldr ip, [ip, #24]
    blx ip
    mov r0, r6
    adr r1, rectangle
    ldr ip, [r0]
    ldr ip, [ip, #88]
    blx ip
    sub sp, sp, #24
    mov r0, #4
    str r0, [sp]
    ldr r0, offscreen
    str r0, [sp, #4]
    mov r0, #0
    str r0, [sp, #8]
    str r0, [sp, #12]
    mov r0, #2
    str r0, [sp, #16]
    mov r0, r4
    mov r1, #0
    mov r2, #0
    mov r3, #4
    ldr ip, [r0]
    ldr ip, [ip, #24]
    blx ip
    add sp, sp, #24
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
device:       .space 4
offscreen:    .space 4
graphics:     .space 4
graphics_id:  .word 0x01002001
rectangle:    .short 0, 0, 4, 4
