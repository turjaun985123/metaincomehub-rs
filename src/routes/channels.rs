use laravel::broadcast::Channels;

pub fn routes(_channel: &mut Channels) {
    // Audit S-F9: the scaffold `example-channel` authorization (which
    // returned `true` for every user) is removed — no app code
    // publishes to it, and a private channel must never authorize
    // everyone by default.
}
