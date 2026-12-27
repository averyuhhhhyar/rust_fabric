package example.text.serializer.gson;

import com.google.gson.*;
import example.text.format.Style;
import java.lang.reflect.Type;

public final class StyleSerializer implements JsonSerializer<Style>, JsonDeserializer<Style> {
    public static final StyleSerializer INSTANCE = new StyleSerializer();

    @Override
    public JsonElement serialize(Style style, Type type, JsonSerializationContext context) {
        return new JsonPrimitive("replacement");
    }

    @Override
    public Style deserialize(JsonElement value, Type type, JsonDeserializationContext context) {
        if (!value.getAsString().equals("replacement")) throw new AssertionError();
        return Style.empty();
    }

    public static void main(String[] args) {
        Gson gson = GsonComponentSerializer.populate(new GsonBuilder()).create();
        String encoded = gson.toJson(Style.empty(), Style.class);
        if (!encoded.equals("\"replacement\"") || gson.fromJson(encoded, Style.class) != Style.empty()) {
            throw new AssertionError(encoded);
        }
    }
}
