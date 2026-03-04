<?php
trait HasName {
    public $name;

    public function getName() {
        return $this->name;
    }
}

class User {
    use HasName;

    public function __construct($name) {
        $this->name = $name;
    }
}

$u = new User("Alice");
echo $u->getName();
echo $u->name;
