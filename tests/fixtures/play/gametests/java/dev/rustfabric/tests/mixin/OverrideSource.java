package dev.rustfabric.tests.mixin;

import dev.rustfabric.tests.PlayTest;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.server.level.ServerPlayer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(ServerPlayer.class)
abstract class OverrideSource implements PlayTest.SourceOverride {
    @Unique private ServerPlayer rustfabric$nextSource;

    @Override
    public ServerPlayer rustfabric$swapSource(ServerPlayer next) {
        var previous = rustfabric$nextSource;
        rustfabric$nextSource = next;
        return previous;
    }

    @Inject(method = "createCommandSourceStack", at = @At("HEAD"), cancellable = true, require = 1, allow = 1)
    private void rustfabric$changeSource(CallbackInfoReturnable<CommandSourceStack> result) {
        ServerPlayer other = rustfabric$swapSource(null);
        if (other != null) result.setReturnValue(other.createCommandSourceStack());
    }
}
