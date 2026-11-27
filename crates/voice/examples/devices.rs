use mutualzz_voice::PlatformAudio;
use mutualzz_voice::libwebrtc::peer_connection_factory::PeerConnectionFactory;

fn main() {
    let factory = PeerConnectionFactory::default();
    let Some(audio) = PlatformAudio::acquire(&factory) else {
        eprintln!("platform audio device module unavailable");
        return;
    };
    let devices = audio.devices();
    println!("inputs:");
    for device in &devices.inputs {
        println!("  {} ({})", device.name, device.guid);
    }
    println!("outputs:");
    for device in &devices.outputs {
        println!("  {} ({})", device.name, device.guid);
    }
}
