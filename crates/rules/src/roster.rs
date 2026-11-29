//! Which input device plays in which slot.

/// Most players at once.
pub const SLOTS: usize = 2;

/// An input device a player can join with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Device {
    Keyboard,
    /// A gamepad, by an id that stays the same while it is connected.
    Gamepad(u64),
}

/// The players in the game, by slot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Roster {
    slots: [Option<Device>; SLOTS],
}

impl Roster {
    /// Join with `device`, taking the lowest free slot.
    /// Refused if the device has already joined or every slot is taken.
    pub fn join(&mut self, device: Device) -> Option<usize> {
        if self.slot_of(device).is_some() {
            return None;
        }
        let slot = self.slots.iter().position(Option::is_none)?;
        self.slots[slot] = Some(device);
        Some(slot)
    }

    /// Leave on purpose. Refused for the last player, so the game always has someone.
    pub fn leave(&mut self, device: Device) -> Option<usize> {
        if self.len() <= 1 {
            return None;
        }
        self.disconnect(device)
    }

    /// The device is gone, so its slot is freed even if it was the last player.
    pub fn disconnect(&mut self, device: Device) -> Option<usize> {
        let slot = self.slot_of(device)?;
        self.slots[slot] = None;
        Some(slot)
    }

    pub fn slot_of(&self, device: Device) -> Option<usize> {
        self.slots.iter().position(|d| *d == Some(device))
    }

    /// Joined devices with their slots, lowest slot first.
    pub fn devices(&self) -> impl Iterator<Item = (usize, Device)> + '_ {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(slot, d)| d.map(|d| (slot, d)))
    }

    pub fn len(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: Device = Device::Gamepad(7);

    #[test]
    fn third_player_refused() {
        let mut r = Roster::default();
        assert_eq!(r.join(Device::Keyboard), Some(0));
        assert_eq!(r.join(PAD), Some(1));
        assert_eq!(r.join(Device::Gamepad(8)), None);
    }

    #[test]
    fn same_device_cannot_join_twice() {
        let mut r = Roster::default();
        assert_eq!(r.join(PAD), Some(0));
        assert_eq!(r.join(PAD), None);
    }

    #[test]
    fn last_cannot_leave() {
        let mut r = Roster::default();
        r.join(Device::Keyboard);
        r.join(PAD);
        assert_eq!(r.leave(PAD), Some(1));
        assert_eq!(r.leave(Device::Keyboard), None);
        assert_eq!(r.slot_of(Device::Keyboard), Some(0));
    }

    #[test]
    fn disconnect_frees_slot() {
        let mut r = Roster::default();
        r.join(PAD);
        assert_eq!(r.disconnect(PAD), Some(0));
        assert_eq!(r.slot_of(PAD), None);
        assert_eq!(r.join(Device::Keyboard), Some(0));
    }

    #[test]
    fn unknown_device_cannot_leave() {
        let mut r = Roster::default();
        r.join(Device::Keyboard);
        assert_eq!(r.leave(PAD), None);
        assert_eq!(r.disconnect(PAD), None);
    }

    #[test]
    fn freed_slot_is_reused() {
        let mut r = Roster::default();
        r.join(Device::Keyboard);
        r.join(PAD);
        r.leave(Device::Keyboard);
        assert_eq!(r.join(Device::Gamepad(9)), Some(0));
        assert_eq!(
            r.devices().collect::<Vec<_>>(),
            vec![(0, Device::Gamepad(9)), (1, PAD)]
        );
    }
}
