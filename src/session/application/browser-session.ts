export async function signOutBrowserSession(
  dispose: () => void,
  logout: () => Promise<void>,
) {
  dispose()
  await logout()
}
