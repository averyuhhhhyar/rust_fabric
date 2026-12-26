package dev.rustfabric.worldedit.mixin;

import dev.rustfabric.worldedit.Feedback;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Observe the real console sender. Substituting a command source changes mod actor resolution. */
@Mixin(MinecraftServer.class)
abstract class ServerConsoleMixin {
    @Inject(method = "sendSystemMessage(Lnet/minecraft/network/chat/Component;)V", at = @At("HEAD"))
    private void rustfabric$console(Component message, CallbackInfo ci) {
        Feedback.console((MinecraftServer) (Object) this, message);
    }
}
