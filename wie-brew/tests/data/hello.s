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
    push {r4, lr}
    cmp r1, #0
    bne key
    @ The start event provides the display. Paint one rectangle.
    ldr r4, [r3, #8]
    mov r0, r4
    adr r1, rectangle
    mov r2, #0
    mov r3, #0xff00
    mov ip, #2
    push {ip, lr}
    ldr ip, [r0]
    ldr ip, [ip, #20]
    blx ip
    add sp, sp, #8
    mov r0, r4
    mov r1, #0
    ldr ip, [r0]
    ldr ip, [ip, #28]
    blx ip
    b handled
key:
    cmp r1, #0x100
    bne handled
    ldr r4, [r0, #4]
    adr r3, entry
    ldr r3, [r3, #-4]
    ldr ip, [r3, #156]
    adr r0, greeting
    blx ip
    mov r0, r4
    mov r1, #0
    ldr ip, [r0]
    ldr ip, [ip, #24]
    blx ip
handled:
    mov r0, #1
    pop {r4, pc}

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
rectangle:    .short 2, 3, 10, 10
greeting:     .asciz "Hello, BREW!\n"
