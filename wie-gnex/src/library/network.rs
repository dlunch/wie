use wie_util::Result;

use super::Context;

pub async fn net_connect(context: &mut Context<'_>, ip: i32, port: i32) -> Result<()> {
    tracing::warn!("stub NetConnect({ip}, {port})");

    context.events.result(0, 0);
    Ok(())
}

pub async fn net_reconnect(context: &mut Context<'_>, ip: i32, port: i32) -> Result<()> {
    tracing::warn!("stub NetReconnect({ip}, {port})");

    context.events.result(0, 0);
    Ok(())
}

pub async fn net_disconnect(context: &mut Context<'_>) -> Result<()> {
    tracing::warn!("stub NetDisconnect()");

    context.events.result(10, 0);
    Ok(())
}

pub async fn net_send(context: &mut Context<'_>, buffer: i32, size: i32) -> Result<()> {
    tracing::warn!("stub NetSend({buffer}, {size})");

    context.vm.cells[context.vm.symbols[0]] = 0;
    Ok(())
}

pub async fn net_state(_context: &mut Context<'_>) -> Result<i32> {
    tracing::warn!("stub NetState()");

    Ok(1)
}
