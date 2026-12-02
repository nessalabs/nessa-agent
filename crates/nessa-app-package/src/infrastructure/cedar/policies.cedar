// An installed app acts on this computer only on itself, only for what its
// manifest asks, and only while this computer's grants name the exact bytes
// that run. Anything else matches no policy and is denied.

@id("app.notify.granted")
permit (principal, action == NessaApp::Action::"notify", resource)
when
{
  principal == resource &&
  principal.grantedFor == context.digest &&
  principal.asks.contains("notifications") &&
  principal.granted.contains("notifications")
};

@id("app.tray.granted")
permit (principal, action == NessaApp::Action::"showTray", resource)
when
{
  principal == resource &&
  principal.grantedFor == context.digest &&
  principal.asks.contains("tray") &&
  principal.granted.contains("tray")
};

@id("app.localCode.granted")
permit (principal, action == NessaApp::Action::"runLocalCode", resource)
when
{
  principal == resource &&
  principal.grantedFor == context.digest &&
  principal.asks.contains("localCode") &&
  principal.granted.contains("localCode")
};
