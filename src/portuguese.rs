//! Oto in European Portuguese, with the words macOS uses where it has them.

use rune::Label;

/// The Portuguese for a piece of the interface.
pub fn text(english: &str) -> Option<&str> {
    Some(match english {
        // Names and numbers that stay as they are.
        "Arena" | "Clear Bass" | "DSEE Extreme" | "English" | "Português" | "DSEE HX" | "Firmware" | "Google Assistant"
        | "Amazon Alexa" | "Manual" | "NC/AMBIENT" | "Speak-to-Chat" | "Surround" | "USB-C" | "Vocal" | "Volume" | "Volume {}" => {
            english
        }
        "31" | "63" | "125" | "250" | "400" | "500" | "1k" | "2k" | "4k" | "8k" | "16k" => english,
        "2.5k" => "2,5k",
        "6.3k" => "6,3k",

        // Noise control.
        "Noise" => "Ruído",
        "Noise Control" => "Controlo de ruído",
        "Noise Canceling" => "Cancelamento de ruído",
        "Wind Reduction" => "Redução de vento",
        "Ambient Sound" => "Som ambiente",
        "Noise Control Off" => "Controlo de ruído desligado",
        "Canceling" => "Cancelamento",
        "Wind" => "Vento",
        "Ambient" => "Ambiente",
        "Ambient Sound Level" => "Nível do som ambiente",
        "Focus on Voice" => "Foco na voz",
        "Voice" => "Voz",

        // The model and its labels.
        "Your headphones. Drag to turn them, press a part to use it." => {
            "Os seus auscultadores. Arraste para os rodar, prima uma peça para a usar."
        }
        "Your headphones. Drag to turn them." => "Os seus auscultadores. Arraste para os rodar.",
        "Touch Panel" => "Painel tátil",
        "Touch Panel On" => "Painel tátil ligado",
        "Touch Panel Off" => "Painel tátil desligado",
        "Cushion" => "Almofada",
        "Cups" => "Conchas",
        "Fold Flat" => "Dobrar",
        "Unfold" => "Desdobrar",
        "Open" => "Abrir",
        "Close" => "Fechar",
        "On" => "Ligado",
        "Off" => "Desligado",
        "{}% Charged" => "{}% de carga",
        "L" => "E",
        "R" => "D",
        "Case {}%" => "Estojo {}%",

        // Connecting.
        "Headphones" => "Auscultadores",
        "Looking…" => "A procurar…",
        "Connecting…" => "A ligar…",
        "Connecting to {}…" => "A ligar a {}…",
        "Not Connected" => "Sem ligação",
        "Connect {}" => "Ligar {}",
        "Try {} Again" => "Tentar {} novamente",
        "{} didn't answer. Are they on?" => "{} sem resposta. Estão ligados?",
        "Pair your headphones in Bluetooth settings first" => "Primeiro, emparelhe os auscultadores nas definições de Bluetooth",
        "Bluetooth Is Off" => "Bluetooth desligado",
        "Bluetooth Is Off Limits" => "Sem acesso ao Bluetooth",
        "Allow Bluetooth in System Settings" => "Permitir Bluetooth nas Definições do Sistema",
        "Disconnect from This Mac" => "Terminar ligação a este Mac",
        "Turn Off {}" => "Desligar {}",
        "Turn them on" => "Ligue-os",
        "Your settings show up here as soon as the headphones connect to this Mac." => {
            "As definições aparecem aqui assim que os auscultadores se ligarem a este Mac."
        }
        "Take a look around" => "Veja-os de todos os lados",
        "Drag to turn the model. Pinch to get closer." => "Arraste para rodar o modelo. Afaste dois dedos para se aproximar.",
        "Press the parts" => "Prima as peças",
        "Open a cushion, fold the cups, or use the buttons and the touch panel as on the real thing." => {
            "Abra uma almofada, dobre as conchas ou use os botões e o painel tátil como nos verdadeiros."
        }

        "Waiting for Your Answer…" => "À espera da sua resposta…",
        "Connect Your Headphones" => "Ligar os auscultadores",
        "Oto reaches your headphones over Bluetooth. macOS asks you to allow it." => {
            "O Oto fala com os auscultadores por Bluetooth. O macOS pede-lhe autorização."
        }

        // The welcome.
        "Help" => "Ajuda",
        "Welcome to Oto" => "Boas-vindas ao Oto",
        "Welcome Tour" => "Visita guiada",
        "Show Again" => "Rever",
        "Skip" => "Saltar",
        "Step {} of {}" => "Passo {} de {}",
        "Your headphones, up close" => "Os seus auscultadores, de perto",
        "Adjust noise control and the equalizer from your Mac. Turn the model, open the cushions and try the buttons." => {
            "Ajuste o controlo de ruído e o equalizador no Mac. Rode o modelo, abra as almofadas e experimente os botões."
        }
        "Get Started" => "Começar",
        "First, Bluetooth" => "Primeiro, o Bluetooth",
        "Oto uses Bluetooth to check the battery, adjust sound and control playback. Choose Allow when macOS asks." => {
            "O Oto usa o Bluetooth para consultar a bateria, ajustar o som e controlar a reprodução. Escolha Permitir \
             quando o macOS perguntar."
        }
        "Continue" => "Continuar",
        "Choose Allow in the window from macOS." => "Escolha Permitir na janela do macOS.",
        "Oto can't use Bluetooth" => "O Oto não pode usar o Bluetooth",
        "Turn on Bluetooth on your Mac" => "Ligue o Bluetooth do Mac",
        "Oto needs it to reach your headphones, and carries on as soon as it's on." => {
            "O Oto precisa dele para chegar aos auscultadores e continua assim que estiver ligado."
        }
        "Without it, Oto can't reach your headphones. Turn Oto on in System Settings, under Privacy & Security › Bluetooth." => {
            "Sem ele, o Oto não chega aos auscultadores. Ative o Oto nas Definições do Sistema, em Privacidade e segurança › \
             Bluetooth."
        }
        "Open System Settings" => "Abrir Definições do Sistema",
        "Look Around First" => "Explorar primeiro",
        "Pair your headphones" => "Emparelhe os auscultadores",
        "With them off, hold the power button until the light blinks blue. Then choose them in Bluetooth settings." => {
            "Com eles desligados, mantenha premido o botão de ligar até a luz piscar a azul. Depois, escolha-os nas \
             definições de Bluetooth."
        }
        "Open Bluetooth Settings" => "Abrir definições de Bluetooth",
        "On the headphones, hold the power button until they start." => {
            "Nos auscultadores, mantenha premido o botão de ligar até arrancarem."
        }
        "{} didn't answer. Check that they're on and close to this Mac." => {
            "{} sem resposta. Veja se estão ligados e perto deste Mac."
        }
        "One Moment…" => "Um momento…",
        "Looking for your headphones…" => "À procura dos auscultadores…",
        "Power Button" => "Botão de ligar",
        "Hold" => "Mantenha premido",
        "{} connected" => "{} ligados",
        "Now try them out" => "Agora, experimente",
        "The parts work like the real ones. Try these on the model, or press one here and Oto does it for you." => {
            "As peças funcionam como as verdadeiras. Experimente no modelo, ou prima aqui e o Oto faz por si."
        }
        "Turn them" => "Rode-os",
        "Drag to look around. Pinch to get closer." => "Arraste para rodar. Afaste dois dedos para se aproximar.",
        "Open a cushion" => "Abra uma almofada",
        "Press one to see the driver inside." => "Prima uma para ver o altifalante lá dentro.",
        "Switch noise control" => "Mude o controlo de ruído",
        "Press the NC/AMBIENT button on the left cup." => "Prima o botão NC/AMBIENT na concha esquerda.",
        "Fold them flat" => "Dobre-os",
        "Press the arm above a cup." => "Prima o braço por cima de uma concha.",
        "done" => "feito",
        "Oto is in the menu bar too, with the battery and noise control." => {
            "O Oto também está na barra de menus, com a bateria e o controlo de ruído."
        }
        "That's all there is to it" => "É só isto",
        "Every label on the model works the same way: press it, or press the part it points at." => {
            "Todas as etiquetas do modelo funcionam assim: prima a etiqueta ou a peça para onde aponta."
        }
        "Start Using Oto" => "Começar a usar o Oto",

        // Equalizer.
        "Equalizer" => "Equalizador",
        "Preset" => "Predefinição",
        "Bright" => "Brilhante",
        "Excited" => "Animado",
        "Mellow" => "Aveludado",
        "Relaxed" => "Relaxado",
        "Treble Boost" => "Reforço de agudos",
        "Bass Boost" => "Reforço de graves",
        "Speech" => "Fala",
        "Custom" => "Personalizado",
        "Custom 1" => "Personalizado 1",
        "Custom 2" => "Personalizado 2",
        "Heavy" => "Pesado",
        "Clear" => "Nítido",
        "Hard" => "Forte",
        "Soft" => "Suave",
        "Other" => "Outro",
        "Bass" => "Graves",
        "Outdoor Festival" => "Festival ao ar livre",
        "Concert Hall" => "Sala de concertos",
        "Club" => "Discoteca",
        "Sound Position" => "Posição do som",
        "Front" => "Frente",
        "Front Left" => "Frente, à esquerda",
        "Front Right" => "Frente, à direita",
        "Rear" => "Atrás",
        "Rear Left" => "Atrás, à esquerda",
        "Rear Right" => "Atrás, à direita",
        "The equalizer and surround don't work over LDAC. A stable connection brings them back, at a lower bit rate." => {
            "O equalizador e o surround não funcionam com LDAC. Uma ligação estável volta a ativá-los, com um débito mais baixo."
        }
        "Use Stable Connection" => "Usar ligação estável",

        // Quality and playback.
        "Quality" => "Qualidade",
        "Prioritize" => "Dar prioridade a",
        "Sound Quality" => "Qualidade do som",
        "Stable Connection" => "Ligação estável",
        "Playback" => "Reprodução",
        "Play" => "Reproduzir",
        "Pause" => "Pausar",
        "Previous Track" => "Faixa anterior",
        "Next Track" => "Faixa seguinte",

        // Controls and system.
        "Controls" => "Controlos",
        "Pause When Taken Off" => "Pausar ao retirar",
        "NC/AMBIENT Button" => "Botão NC/AMB",
        "NC, Ambient and Off" => "Os três modos",
        "NC and Ambient" => "NC e ambiente",
        "NC and Off" => "NC e desligado",
        "Ambient and Off" => "Ambiente e desligado",
        "System" => "Sistema",
        "NC Optimizer" => "Otimizador de NC",
        "Start" => "Iniciar",
        "Measuring Fit…" => "A medir o ajuste…",
        "Measuring Pressure…" => "A medir a pressão…",
        "Finishing…" => "A terminar…",
        "Voice Guidance" => "Orientação por voz",
        "Turn Off" => "Desligar",
        "After 5 Minutes" => "Após 5 minutos",
        "After 30 Minutes" => "Após 30 minutos",
        "After 1 Hour" => "Após 1 hora",
        "After 3 Hours" => "Após 3 horas",
        "When Taken Off" => "Ao retirar",
        "Never" => "Nunca",
        "{}, the latest" => "{}, a mais recente",
        "About {}" => "Acerca de {}",

        // Settings.
        "Settings" => "Definições",
        "Settings…" => "Definições…",
        "Appearance" => "Apresentação",
        "Theme" => "Tema",
        "Light" => "Claro",
        "Dark" => "Escuro",
        "Language" => "Idioma",
        "Automatic" => "Automático",
        "3D Model" => "Modelo 3D",
        "Color" => "Cor",
        "Headphone Color" => "Cor dos auscultadores",
        "Same as Yours" => "Igual aos seus",
        "Black" => "Preto",
        "Silver" => "Prateado",
        "Midnight Blue" => "Azul meia-noite",
        "Forest Green" => "Verde floresta",
        "Burgundy" => "Bordô",
        "Smoky Pink" => "Rosa fumado",
        "Labels" => "Etiquetas",
        "Sound Waves" => "Ondas sonoras",
        "General" => "Geral",
        "Open at Login" => "Abrir ao iniciar sessão",
        "Show in Menu Bar" => "Mostrar na barra de menus",
        "Battery Percentage" => "Percentagem da bateria",

        // Menus.
        "Model" => "Modelo",
        "Fold or Unfold" => "Dobrar ou desdobrar",
        "Open or Close Left Cushion" => "Abrir ou fechar a almofada esquerda",
        "Open or Close Right Cushion" => "Abrir ou fechar a almofada direita",
        "Next Color" => "Cor seguinte",
        "Open Oto" => "Abrir o Oto",
        "Quit Oto" => "Sair do Oto",
        _ => return None,
    })
}

/// The help for the setting whose English name is `name`, as in `help.rs`.
pub fn about(name: &str) -> Option<&'static str> {
    Some(match name {
        // Noise control.
        "Noise Canceling" => "Bloqueia o máximo possível de som exterior.",
        "Wind Reduction" => "Cancelamento de ruído com menos microfones, para o vento não fazer barulho neles.",
        "Ambient Sound" => "Deixa entrar o que se passa à sua volta através dos microfones.",
        "Noise Control Off" => "Não bloqueia o som nem o deixa entrar. É o modo que gasta menos bateria.",
        "Focus on Voice" => "Deixa passar as vozes e atenua o resto do ruído.",
        // Equalizer.
        "Preset" => {
            "Definições do equalizador já preparadas. Mover um cursor muda para Manual, a não ser que esteja ativa uma \
             predefinição personalizada."
        }
        "Surround" => {
            "Junta o eco de um recinto, para a música soar como se fosse tocada lá. São os próprios auscultadores que o \
             fazem, e estes são os recintos que têm."
        }
        "Sound Position" => "Faz o som vir de uma direção, como se as colunas estivessem lá. Desligado é o estéreo normal.",
        // Quality.
        "DSEE HX" => {
            "Reconstrói os agudos que a música perde ao ser comprimida, como no streaming e em MP3. Fica em pausa com LDAC \
             e enquanto o surround ou o equalizador estiverem ligados."
        }
        "DSEE Extreme" => "Reconstrói os agudos que a música perde ao ser comprimida, como no streaming e em MP3.",
        "Prioritize" => {
            "Qualidade do som usa a melhor ligação que os dois lados têm. Ligação estável envia menos dados, para haver \
             menos cortes em locais movimentados."
        }
        // Controls.
        "Speak-to-Chat" => "Pausa a música e deixa entrar o som quando começa a falar.",
        "Touch Panel" => "Os gestos e toques na concha direita que mudam o volume e as faixas, e que reproduzem e pausam a música.",
        "NC/AMBIENT Button" => "O que o botão da concha esquerda faz quando o prime.",
        // System.
        "NC Optimizer" => {
            "Ajusta o cancelamento de ruído à sua cabeça e à pressão do ar. Ponha primeiro os auscultadores; vai ouvir \
             alguns sons de teste. Vale a pena repetir com óculos, um penteado novo ou num avião."
        }
        "Voice Guidance" => "A voz que diz coisas como “Bluetooth connected”.",
        "Turn Off" => "Quando é que os auscultadores se desligam sozinhos para poupar bateria.",
        "Firmware" => "O software dentro dos auscultadores. As atualizações vêm da aplicação da Sony para telemóveis, não do Oto.",
        // Settings.
        "Labels" => "Os nomes e atalhos que apontam para as peças do modelo.",
        "Sound Waves" => "As ondas que chegam às conchas quando o controlo de ruído muda.",
        "Show in Menu Bar" => "A bateria e o controlo de ruído, sem abrir a janela.",
        _ => return None,
    })
}

/// What Rune puts in the menu bar and in menus by itself.
pub fn label(label: Label<'_>) -> Option<String> {
    Some(match label {
        Label::Menu("Edit") => "Editar".into(),
        Label::Menu("Window") => "Janela".into(),
        Label::Menu(name) => text(name)?.into(),
        Label::About(app) => format!("Acerca do {app}"),
        Label::Services => "Serviços".into(),
        Label::Hide(app) => format!("Ocultar o {app}"),
        Label::HideOthers => "Ocultar outras aplicações".into(),
        Label::ShowAll => "Mostrar tudo".into(),
        Label::Quit(app) => format!("Sair do {app}"),
        Label::Undo => "Desfazer".into(),
        Label::Redo => "Refazer".into(),
        Label::Cut => "Cortar".into(),
        Label::Copy => "Copiar".into(),
        Label::Paste => "Colar".into(),
        Label::SelectAll => "Selecionar tudo".into(),
        Label::StartDictation => "Iniciar ditado…".into(),
        Label::EmojiAndSymbols => "Emoji e símbolos".into(),
        Label::SpellingAndGrammar => "Ortografia e gramática".into(),
        Label::CheckSpellingWhileTyping => "Corrigir ortografia ao escrever".into(),
        Label::Substitutions => "Substituições".into(),
        Label::SmartQuotes => "Aspas curvas".into(),
        Label::SmartDashes => "Traços formatados".into(),
        Label::TextReplacement => "Substituição de texto".into(),
        Label::Minimize => "Minimizar".into(),
        Label::Zoom => "Aumentar/reduzir".into(),
        Label::Close => "Fechar".into(),
        Label::BringAllToFront => "Passar tudo para a frente".into(),
        Label::ContextMenu => "Menu contextual".into(),
        Label::Cancel => "Cancelar".into(),
        _ => return None,
    })
}
