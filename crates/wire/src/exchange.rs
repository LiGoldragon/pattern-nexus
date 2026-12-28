//! Both Belief Nexus sockets speak `signal`'s exchange layer, which
//! `nexus-exchange` frames and `nexus-serving` serves. Each greets with the
//! generated greeting of its own call and dependencies.


/// The authored source of the public call contract, whose digest greets the
/// public socket.
pub const PUBLIC_CALL_LOGOS: &str = include_str!("../logos/public-call.logos");

/// The authored source of the meta call contract, whose digest greets the
/// meta socket.
pub const META_CALL_LOGOS: &str = include_str!("../logos/meta-call.logos");



#[cfg(test)]
mod tests {
    use crate::PlaceNaming;
    use signal::Greeting;

    #[test]
    fn the_two_call_contracts_greet_with_different_digests() {
        assert_ne!(
            crate::public_call::Input::GREETING,
            crate::meta_call::Input::GREETING
        );
    }

    #[test]
    fn socket_names_stay_the_same_and_belief_names_its_matrix() {
        let names = crate::BeliefNexus::socket_names();
        assert_eq!(names.public_nexus_socket.0, "belief.sock");
        assert_eq!(names.meta_nexus_socket.0, "belief-meta.sock");
        assert_eq!(names.public_translator_socket.0, "belief-translator.sock");
        assert_eq!(
            names.meta_translator_socket.0,
            "belief-meta-translator.sock"
        );
        assert_eq!(crate::BeliefNexus::memory_file().0, "belief.matrix");
    }
}
