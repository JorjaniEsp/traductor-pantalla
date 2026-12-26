# Traductor de Pantalla

Traduce cualquier texto que se vea en la pantalla de Windows, o el que escribás. Hecho en Rust con Tauri; el reconocimiento y la traducción los hace Gemini en una sola llamada.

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

1. En GitHub, abrí **Actions** y entrá a la última ejecución con check verde.
2. En **Artifacts**, descargá `traductor-pantalla-windows` y descomprimilo.
3. Poné el `.exe` en una carpeta fija y abrilo desde ahí, no desde el zip. Como no está firmado, Windows puede mostrar un aviso.

### Compilarlo

Hacen falta [Rust](https://rustup.rs) y las Build Tools de Visual Studio con C++.

```bash
git clone -b rust-tauri https://github.com/JorjaniEsp/traductor-pantalla.git
cd traductor-pantalla
cargo run --release
```

El ejecutable queda en `target/release/traductor-pantalla.exe`.

## Clave de API

La primera vez se abren los ajustes. Creá una clave en [aistudio.google.com](https://aistudio.google.com) y pegala ahí. Se guarda en el Administrador de credenciales de Windows, nunca en un archivo del proyecto.

La cuota de la API es aparte de la suscripción a la app de Gemini.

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
```

## Licencia

MIT © JorjaniEsp
