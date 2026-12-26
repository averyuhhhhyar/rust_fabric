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
    AttackBlockCallback::EVENT.register(|_, _, _, _, _| Ok(Pass));
    AttackBlockCallback::EVENT.register(|player, level, hand, pos, face| {
        let actor = fabric::server::commands::with_player(player, |_| {
            panic!("client supplied a server context")
        })?;
        assert_eq!(actor, None::<()>);
        assert_eq!(hand, InteractionHand::MainHand);
        assert_eq!(face, Direction::Up);
        assert!(level.is_client_side()?);
        assert_eq!(pos.above()?.y()?, pos.y()? + 1);
        Ok(Fail)
    });
    AttackBlockCallback::EVENT.register(|_, _, _, _, _| panic!("first non-pass wins"));
    AttackEntityCallback::EVENT.register(|_, _, _, _, hit| {
        assert!(hit.is_none());
        Ok(SuccessServer)
    });

    UseBlockCallback::EVENT.register(|_, _, _, hit| {
        assert_eq!(hit.direction()?, Direction::Up);
        assert_eq!(hit.type_()?, HitResultType::Block);
        Ok(Consume)
    });
    UseEntityCallback::EVENT.register(|_, _, _, entity, hit| {
        assert_eq!(entity.id()?, hit.entity()?.id()?);
        assert_eq!(hit.type_()?, HitResultType::Entity);
        Ok(Success)
    });
    UseItemCallback::EVENT.register(|player, _, hand| {
        assert_eq!(hand, InteractionHand::OffHand);
        assert_eq!(
            player.item_in_hand(hand)?.count()?,
            player.offhand_item()?.count()?
        );
        Ok(Pass)
    });
    ItemEvents::USE_ON.register(|context| {
        assert_eq!(context.hand()?, InteractionHand::MainHand);
        assert_eq!(context.clicked_face()?, Direction::Up);
        assert!(context.player()?.is_some());
        Ok(Some(TryWithEmptyHand))
    });
    ItemEvents::USE.register(|_, _, _| Ok(None));
    BlockEvents::USE_ITEM_ON.register(|stack, state, level, pos, player, hand, hit| {
        assert_eq!(stack.count()?, player.item_in_hand(hand)?.count()?);
        assert_eq!(level.block_state(pos)?.is_air()?, state.is_air()?);
        assert_eq!(pos.as_long()?, hit.block_pos()?.as_long()?);
        Ok(Some(Success))
    });
    BlockEvents::USE_WITHOUT_ITEM.register(|_, _, _, _, _| Ok(None));
    BlockEvents::USE_WITHOUT_ITEM.register(|_, _, _, _, _| Ok(Some(Pass)));
    BlockEvents::USE_WITHOUT_ITEM.register(|_, _, _, _, _| panic!("first non-null wins"));
}
