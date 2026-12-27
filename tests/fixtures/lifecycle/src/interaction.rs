//! Verify all standard Fabric interaction decisions against their real invokers.
use fabric::client::event::ClientPreAttackCallback;
use fabric::event::{
    AttackBlockCallback, AttackEntityCallback, BlockEvents, ItemEvents, UseBlockCallback,
    UseEntityCallback, UseItemCallback,
};
use fabric::minecraft::{Direction, HitResultType, InteractionHand, InteractionResult};

pub fn install() {
    use InteractionResult::{Consume, Fail, Pass, Success, SuccessServer, TryWithEmptyHand};

    ClientPreAttackCallback::EVENT.register(|_, _, clicks| Ok(clicks == 41));
    ClientPreAttackCallback::EVENT.register(|_, _, clicks| {
        assert_ne!(clicks, 41);
        Ok(false)
    });
    // The integrated server shares the same Fabric listeners. Decline real server
    // interactions so the registered blocks and items can handle them.
    AttackBlockCallback::EVENT.register(|_, _, _, _, _| Ok(Pass));
    AttackBlockCallback::EVENT.register(|player, level, hand, pos, face| {
        if !level.is_client_side()? {
            return Ok(Pass);
        }
        let actor = fabric::server::commands::with_player(player, |_| {
            panic!("client supplied a server context")
        })?;
        assert_eq!(actor, None::<()>);
        assert_eq!(hand, InteractionHand::MainHand);
        assert_eq!(face, Direction::Up);
        assert_eq!(pos.above()?.y()?, pos.y()? + 1);
        Ok(Fail)
    });
    AttackBlockCallback::EVENT.register(|_, level, _, _, _| {
        assert!(!level.is_client_side()?, "first non-pass wins");
        Ok(Pass)
    });
    AttackEntityCallback::EVENT.register(|_, level, _, _, hit| {
        if !level.is_client_side()? {
            return Ok(Pass);
        }
        assert!(hit.is_none());
        Ok(SuccessServer)
    });

    UseBlockCallback::EVENT.register(|_, level, _, hit| {
        if !level.is_client_side()? {
            return Ok(Pass);
        }
        assert_eq!(hit.direction()?, Direction::Up);
        assert_eq!(hit.type_()?, HitResultType::Block);
        Ok(Consume)
    });
    UseEntityCallback::EVENT.register(|_, level, _, entity, hit| {
        if !level.is_client_side()? {
            return Ok(Pass);
        }
        assert_eq!(entity.id()?, hit.entity()?.id()?);
        assert_eq!(hit.type_()?, HitResultType::Entity);
        Ok(Success)
    });
    UseItemCallback::EVENT.register(|player, level, hand| {
        if !level.is_client_side()? {
            return Ok(Pass);
        }
        assert_eq!(hand, InteractionHand::OffHand);
        assert_eq!(
            player.item_in_hand(hand)?.count()?,
            player.offhand_item()?.count()?
        );
        Ok(Pass)
    });
    ItemEvents::USE_ON.register(|context| {
        if !context.level()?.is_client_side()? {
            return Ok(None);
        }
        assert_eq!(context.hand()?, InteractionHand::MainHand);
        assert_eq!(context.clicked_face()?, Direction::Up);
        assert!(context.player()?.is_some());
        Ok(Some(TryWithEmptyHand))
    });
    ItemEvents::USE.register(|_, _, _| Ok(None));
    BlockEvents::USE_ITEM_ON.register(|stack, state, level, pos, player, hand, hit| {
        if !level.is_client_side()? {
            return Ok(None);
        }
        assert_eq!(stack.count()?, player.item_in_hand(hand)?.count()?);
        assert_eq!(level.block_state(pos)?.is_air()?, state.is_air()?);
        assert_eq!(pos.as_long()?, hit.block_pos()?.as_long()?);
        Ok(Some(Success))
    });
    BlockEvents::USE_WITHOUT_ITEM.register(|_, _, _, _, _| Ok(None));
    BlockEvents::USE_WITHOUT_ITEM
        .register(|_, level, _, _, _| Ok(level.is_client_side()?.then_some(Pass)));
    BlockEvents::USE_WITHOUT_ITEM.register(|_, level, _, _, _| {
        assert!(!level.is_client_side()?, "first non-null wins");
        Ok(None)
    });
}
