package dev.rustfabric.tests;

import java.util.ArrayList;
import java.util.concurrent.CompletableFuture;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.sound.v1.FabricSoundInstance;
import net.minecraft.client.resources.sounds.SoundInstance;
import net.minecraft.client.sounds.AudioStream;
import net.minecraft.client.sounds.SoundBufferLibrary;
import net.minecraft.client.sounds.SoundEventListener;
import net.minecraft.resources.Identifier;

final class SoundChecks {
    // Intercept at the real Fabric stream boundary. Never open or play an audio file.
    private static final class Requests extends SoundBufferLibrary {
        private Identifier last;
        private boolean repeat;

        Requests() {
            super(id -> { throw new AssertionError("Unexpected audio request"); });
        }

        @Override
        public CompletableFuture<AudioStream> getStream(Identifier id, boolean requested) {
            last = id;
            repeat = requested;
            return CompletableFuture.failedFuture(new UnsupportedOperationException("Observed stream request"));
        }
    }

    static void run(ClientGameTestContext context) {
        var seen = new ArrayList<SoundInstance>();
        SoundEventListener listener = (sound, event, range, loaded) -> {
            if (sound.getIdentifier().getNamespace().equals("rustfabric_lifecycle")) seen.add(sound);
        };
        context.runOnClient(client -> client.getSoundManager().addListener(listener));
        try {
            ClientKeyChecks.exercise(context);
            context.runOnClient(client -> {
                if (seen.size() != 2) throw new AssertionError("Expected two zero-volume UI sound requests: " + seen);
                var button = seen.getFirst();
                var relay = seen.getLast();
                if (!button.getIdentifier().getPath().equals("button") || !relay.getIdentifier().getPath().equals("relay")
                        || !relay.getSound().shouldStream() || button.getVolume() != 0 || relay.getVolume() != 0
                        || !relay.isRelative() || !FabricSoundInstance.EMPTY_SOUND.equals(relay.getSound().getLocation())) {
                    throw new AssertionError("Unexpected sound properties");
                }
                var requests = new Requests();
                var expected = button.getSound().getPath();
                ((FabricSoundInstance) button).getAudioStream(requests, expected, false);
                if (!expected.equals(requests.last) || requests.repeat) throw new AssertionError("Default path");
                ((FabricSoundInstance) relay).getAudioStream(requests, relay.getSound().getPath(), true);
                if (!expected.equals(requests.last) || !requests.repeat) throw new AssertionError("Replacement path");
            });
        } finally {
            context.runOnClient(client -> client.getSoundManager().removeListener(listener));
        }
    }
}
