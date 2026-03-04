<?php
trait DefaultGreet {
    public function greet() {
        echo "default";
    }
}

class Custom {
    use DefaultGreet;

    public function greet() {
        echo "custom";
    }
}

$c = new Custom();
$c->greet();

// Also test trait with inheritance
class Base {
    public function hello() {
        echo "base";
    }
}

trait ExtraHello {
    public function hello() {
        echo "trait";
    }
}

class Child extends Base {
    use ExtraHello;
}

$ch = new Child();
$ch->hello();
