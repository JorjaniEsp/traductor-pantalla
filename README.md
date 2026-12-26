# Traductor de Pantalla

Traduce al español cualquier texto que se vea en Windows, y respeta el código. Pensado para leer documentación, JavaDoc y mensajes de error en inglés sin salir de lo que estás haciendo.

Está hecho en Rust con Tauri. La lectura de la imagen y la traducción las hace Gemini en una sola llamada.

| Una palabra | Documentación y código |
|---|---|
| ![Tarjeta de la palabra deprecated con su traducción, uso en programación y ejemplo](docs/palabra.png) | ![Traducción con palabras de código resaltadas y un bloque de Java con colores](docs/codigo.png) |

## Uso

| Atajo | Qué hace |
|---|---|
| `Alt + A` | Congela la pantalla para elegir una zona y traducirla al español |
| `Alt + Q` | Traduce lo que tengas seleccionado en cualquier programa. Si no hay nada, abre una ventanita para escribir |

**Al elegir una zona:** arrastrá para marcarla, ajustala con los tiradores y confirmá con `Enter`, doble clic o **Traducir**. `Esc` o clic derecho cancelan. En Ajustes podés hacer que traduzca apenas soltás el mouse.

**En la ventanita:** `Enter` traduce, `Shift + Enter` baja de línea, `Tab` invierte el idioma, `Ctrl + C` copia y `Esc` cierra. Del español pasa al inglés; de cualquier otro idioma, al español. Una palabra trae además otras opciones, su uso en programación y un ejemplo, cuando aplican.

**Lo ya traducido** en la ventanita se guarda solo en tu computadora y sale al instante si se repite. Se borra desde Ajustes. Las capturas no se guardan.

**Lo seleccionado** se lee con el portapapeles, que después vuelve a como estaba. Los formatos especiales, como celdas de Excel, pueden perderse.

**Código:** se muestra con sangría y colores parecidos a los de IntelliJ, y solo se traducen los comentarios. Como sale de leer una imagen, revisalo antes de pegarlo en un proyecto.

La app vive junto al reloj. Ahí están los ajustes, el inicio con Windows y la opción de salir.

## Instalación

### Descargar el .exe

1. Con tu cuenta de GitHub, abrí las [compilaciones de main](https://github.com/JorjaniEsp/traductor-pantalla/actions/workflows/compilar.yml?query=branch%3Amain) y entrá a la más reciente con check verde.
2. Abajo, en **Artifacts**, descargá `traductor-pantalla-windows` y descomprimilo.
3. Poné el `.exe` en una carpeta fija y abrilo desde ahí, no desde el zip. Como no está firmado, Windows puede mostrar un aviso.

### Compilarlo

Hacen falta Windows 10 u 11, [Rust](https://rustup.rs) y las Build Tools de Visual Studio con C++.

```bash
git clone https://github.com/JorjaniEsp/traductor-pantalla.git
cd traductor-pantalla
cargo run --release
```

El ejecutable queda en `target/release/traductor-pantalla.exe`.

## Clave de API

La primera vez se abren los ajustes. Creá una clave en [Google AI Studio](https://aistudio.google.com/apikey) y pegala ahí. Se guarda en el Administrador de credenciales de Windows, nunca en un archivo del proyecto.

Cada traducción nueva gasta una consulta de la API, que tiene su propia cuota, aparte de la app de Gemini. Los planes de pago de Google AI incluyen créditos mensuales para la API, que se reclaman en AI Studio.

Lo que se traduce se envía a Google, y en el nivel gratuito puede usarlo para mejorar sus productos. No traduzcas contraseñas ni datos privados.

## Configuración

Los atajos se cambian en `%APPDATA%\com.jorjaniesp.traductor-pantalla\config.json`, que aparece al guardar cualquier ajuste. Hay que reiniciar la app.

```json
{
  "version": 2,
  "modelo": "gemini-3.5-flash-lite",
  "traducir_al_soltar": false,
  "atajo_pantalla": "Alt+A",
  "atajo_texto": "Alt+Q"
}
```

## Estructura

```
src/
├── main.rs       # Arranque, atajos y comandos
├── captura.rs    # Captura de monitores y recorte
├── gemini.rs     # Llamada a Gemini en streaming
├── seleccion.rs  # Texto seleccionado en otros programas
├── memoria.rs    # Traducciones ya hechas
├── ventanas.rs   # Selector, tarjeta y ajustes
├── bandeja.rs    # Ícono junto al reloj
└── config.rs     # Preferencias y clave
ui/               # HTML, CSS y JS de las ventanas
docs/             # Imágenes de este README
```

## Versión anterior

La primera versión, en Python, está en la rama [`python`](https://github.com/JorjaniEsp/traductor-pantalla/tree/python).

## Licencia

MIT © JorjaniEsp
